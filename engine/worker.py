"""Music Shredder separation engine.

Runs inside the app's isolated Python venv. The Rust app embeds this file,
writes it next to the venv and runs it with a single JSON job argument.
Every message to the app is one JSON object per line on stdout:

    {"type": "stage", "id": "vocals", "label": "..."}
    {"type": "progress", "stage": "vocals", "fraction": 0.42}
    {"type": "log", "message": "..."}
    {"type": "done", "stems": {"vocals": "/abs/vocals.wav", ...}}
    {"type": "error", "message": "..."}

Pipeline (the chain the UVR community uses for best results):
  1. Vocal stage: Mel-Band / BS-RoFormer models split vocals from the mix.
     Ultra mode runs two RoFormers and averages their vocal estimates.
  2. Instrumental = mix - vocals, so vocals + instrumental always rebuild
     the original exactly (no lost energy, no double-counted bleed).
  3. Stem stage (4/6 stems): Demucs v4 splits the clean instrumental into
     drums / bass / other (/ guitar / piano). Demucs' own vocal guess on an
     instrumental is leakage, so it is folded back into "other".
  4. All stems share one safety gain, so their relative balance is kept and
     nothing clips when exported to integer formats.
"""

from __future__ import annotations

import json
import logging
import os
import re
import shutil
import sys
import tempfile
import time
import traceback

PROTOCOL_VERSION = 3

VOCAL_MODELS = {
    # BS-RoFormer viperx 1297: fast, strong instrumental (SDR 16.5).
    "fast": ["model_bs_roformer_ep_317_sdr_12.9755.ckpt"],
    # Mel-Band RoFormer by Kimberley Jensen: best single-model vocals (SDR 12.6).
    "high": ["vocals_mel_band_roformer.ckpt"],
    # Average of two different RoFormer architectures (diversity helps ensembles).
    "ultra": ["vocals_mel_band_roformer.ckpt", "model_bs_roformer_ep_317_sdr_12.9755.ckpt"],
}

STEM_MODELS = {
    (4, "fast"): ("htdemucs.yaml", 1),
    (4, "high"): ("htdemucs_ft.yaml", 1),
    (4, "ultra"): ("htdemucs_ft.yaml", 2),
    (6, "fast"): ("htdemucs_6s.yaml", 1),
    (6, "high"): ("htdemucs_6s.yaml", 2),
    (6, "ultra"): ("htdemucs_6s.yaml", 4),
}

SAFE_PEAK = 0.989

# Which signal Demucs splits into instruments: "mix" or "instrumental".
STEM_INPUT = "mix"


_OUT = sys.stdout


def isolate_stdout() -> None:
    """Keep fd 1 for our JSON protocol only; native libraries (onnxruntime,
    CUDA) print warnings straight to fd 1, so route everything else to stderr."""
    global _OUT
    _OUT = os.fdopen(os.dup(1), "w", encoding="utf-8", buffering=1)
    os.dup2(2, 1)
    sys.stdout = sys.stderr


def emit(kind: str, **payload) -> None:
    payload["type"] = kind
    _OUT.write(json.dumps(payload, ensure_ascii=False) + "\n")
    _OUT.flush()


class _Progress:
    """Stands in for tqdm inside audio-separator so progress reaches the app."""

    stage = "prepare"
    last_emit = 0.0

    def __init__(self, iterable=None, total=None, *args, **kwargs):
        self.iterable = iterable
        if total is None and iterable is not None:
            try:
                total = len(iterable)
            except TypeError:
                total = None
        self.total = total or 0
        self.n = 0

    def _report(self, force: bool = False) -> None:
        if not self.total:
            return
        now = time.monotonic()
        if force or now - _Progress.last_emit > 0.15:
            _Progress.last_emit = now
            emit("progress", stage=_Progress.stage, fraction=min(self.n / self.total, 1.0))

    def __iter__(self):
        for item in self.iterable:
            yield item
            self.n += 1
            self._report()
        self._report(force=True)

    def __len__(self):
        return self.total

    def update(self, n=1):
        self.n += n
        self._report()

    def close(self):
        pass

    def set_description(self, *args, **kwargs):
        pass

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def install_progress_hooks() -> None:
    import types

    from audio_separator.separator import separator as sep_mod
    from audio_separator.separator.architectures import mdx_separator, mdxc_separator, vr_separator
    from audio_separator.separator.uvr_lib_v5.demucs import apply as demucs_apply

    for mod in (sep_mod, mdx_separator, mdxc_separator, vr_separator):
        mod.tqdm = _Progress
    demucs_apply.tqdm = types.SimpleNamespace(tqdm=_Progress)


class _LogBridge(logging.Handler):
    def emit(self, record):  # noqa: A003 - logging API
        msg = record.getMessage()
        if "soundfile for writing" in msg:
            return
        if record.levelno >= logging.WARNING or any(
            key in msg for key in ("Loading model", "Downloading", "Using CUDA", "CUDA is available", "MPS", "CPU")
        ):
            emit("log", message=msg)


def make_separator(model_dir: str, out_dir: str, quality: str, shifts: int = 1):
    from audio_separator.separator import Separator

    return Separator(
        log_level=logging.INFO,
        model_file_dir=model_dir,
        output_dir=out_dir,
        output_format="WAV",
        use_soundfile=True,
        normalization_threshold=1.0,
        sample_rate=44100,
        use_autocast=quality == "fast",
        mdxc_params={
            "segment_size": 256,
            "override_model_segment_size": False,
            "batch_size": 1,
            # Lower overlap is ~4x faster; quality modes keep more overlap.
            "overlap": {"fast": 2, "high": 4, "ultra": 8}[quality],
            "pitch_shift": 0,
        },
        demucs_params={
            "segment_size": "Default",
            "shifts": shifts,
            "overlap": 0.25,
            "segments_enabled": True,
        },
    )


def run_model(model_dir, work, quality, model, src, tag, shifts=1):
    """Run one model, return {stem_name_lower: ndarray(channels, samples)}."""
    import soundfile as sf

    out_dir = os.path.join(work, tag)
    os.makedirs(out_dir, exist_ok=True)
    sep = make_separator(model_dir, out_dir, quality, shifts)
    sep.load_model(model_filename=model)
    files = sep.separate(src)
    stems = {}
    for f in files:
        path = f if os.path.isabs(f) else os.path.join(out_dir, f)
        name = os.path.basename(path)
        found = re.findall(r"_\(([^()]+)\)", name)
        stem = found[-1].lower() if found else os.path.splitext(name)[0].lower()
        data, _sr = sf.read(path, dtype="float32", always_2d=True)
        stems[stem] = data.T
    del sep
    try:
        import torch

        if torch.cuda.is_available():
            torch.cuda.empty_cache()
    except Exception:  # noqa: BLE001
        pass
    return stems


def fit(arr, length):
    if arr.shape[1] >= length:
        return arr[:, :length]
    import numpy as np

    return np.pad(arr, ((0, 0), (0, length - arr.shape[1])))


def separate(job: dict) -> dict:
    import numpy as np
    import soundfile as sf

    src = job["input"]
    out = job["output_dir"]
    quality = job.get("quality", "high")
    stems_n = int(job.get("stems", 4))
    model_dir = job["model_dir"]
    os.makedirs(out, exist_ok=True)
    os.makedirs(model_dir, exist_ok=True)

    install_progress_hooks()
    logging.getLogger("audio_separator").addHandler(_LogBridge())

    try:
        import torch

        if torch.cuda.is_available():
            emit("log", message=f"GPU: {torch.cuda.get_device_name(0)}")
        else:
            emit("log", message="GPU not available, running on CPU (slow).")
    except Exception:  # noqa: BLE001
        pass

    mix, sr = sf.read(src, dtype="float32", always_2d=True)
    mix = mix.T
    if mix.shape[0] == 1:
        mix = np.repeat(mix, 2, axis=0)
    length = mix.shape[1]

    work = tempfile.mkdtemp(prefix="shred_", dir=job.get("temp_dir") or None)
    try:
        # Work on a plainly named copy: model output names embed the input name.
        mix_path = os.path.join(work, "mix.wav")
        sf.write(mix_path, mix.T, sr, subtype="FLOAT")
        src = mix_path
        models = VOCAL_MODELS[quality]
        plan = [f"vocals{i + 1}" if len(models) > 1 else "vocals" for i in range(len(models))]
        if stems_n in (4, 6):
            plan.append("stems")
        emit("plan", stages=plan)
        vocal_estimates = []
        for i, model in enumerate(models):
            stage = f"vocals{i + 1}" if len(models) > 1 else "vocals"
            _Progress.stage = stage
            emit("stage", id=stage, label=f"Vocals · {model}", index=i, count=len(models))
            stems = run_model(model_dir, work, quality, model, src, f"v{i}")
            vocals = stems.get("vocals")
            if vocals is None:
                raise RuntimeError(f"{model} returned no vocal stem: {sorted(stems)}")
            vocal_estimates.append(fit(vocals, length))

        vocals = np.mean(vocal_estimates, axis=0) if len(vocal_estimates) > 1 else vocal_estimates[0]
        instrumental = mix - vocals
        result = {"vocals": vocals, "instrumental": instrumental}

        if stems_n in (4, 6):
            model, shifts = STEM_MODELS[(stems_n, quality)]
            _Progress.stage = "stems"
            emit("stage", id="stems", label=f"Instruments · {model}")
            if job.get("stem_input", STEM_INPUT) == "mix":
                # Demucs sees the full mix (what it was trained on); its drums,
                # bass, guitar, piano are kept and "other" becomes whatever of
                # the RoFormer instrumental they don't explain, so the stems
                # still sum exactly to the instrumental.
                parts = run_model(model_dir, work, quality, model, src, "d", shifts)
                parts.pop("vocals", None)
                parts.pop("other", None)
                other = instrumental.copy()
                for name, data in parts.items():
                    result[name] = fit(data, length)
                    other -= result[name]
            else:
                inst_path = os.path.join(work, "instrumental.wav")
                sf.write(inst_path, instrumental.T, sr, subtype="FLOAT")
                parts = run_model(model_dir, work, quality, model, inst_path, "d", shifts)
                leak = fit(parts.pop("vocals", np.zeros_like(instrumental)), length)
                other = fit(parts.pop("other", np.zeros_like(instrumental)), length) + leak
                for name, data in parts.items():
                    result[name] = fit(data, length)
            result["other"] = other

        _Progress.stage = "write"
        emit("stage", id="write", label="Writing stems")
        peak = max(float(np.abs(a).max()) for a in result.values())
        gain = SAFE_PEAK / peak if peak > SAFE_PEAK else 1.0
        if gain < 1.0:
            emit("log", message=f"Applied shared safety gain {20 * np.log10(gain):.2f} dB to avoid clipping.")

        paths = {}
        for name, data in result.items():
            path = os.path.join(out, f"{name}.wav")
            sf.write(path, (data * gain).T, sr, subtype="FLOAT")
            paths[name] = path
        return paths
    finally:
        if not job.get("keep_temp"):
            shutil.rmtree(work, ignore_errors=True)


def self_check() -> None:
    info = {"protocol": PROTOCOL_VERSION}
    try:
        import audio_separator  # noqa: F401
        import onnxruntime  # noqa: F401
        import soundfile  # noqa: F401
        import torch

        info["torch"] = torch.__version__
        info["cuda"] = bool(torch.cuda.is_available())
        info["device"] = torch.cuda.get_device_name(0) if info["cuda"] else "CPU"
        info["ok"] = True
    except Exception as exc:  # noqa: BLE001
        info["ok"] = False
        info["error"] = f"{type(exc).__name__}: {exc}"
    emit("check", **info)


def main() -> int:
    isolate_stdout()
    if len(sys.argv) >= 2 and sys.argv[1] == "--check":
        self_check()
        return 0
    if len(sys.argv) < 2:
        emit("error", message="usage: worker.py <job.json> | --check")
        return 2
    try:
        with open(sys.argv[1], encoding="utf-8") as fh:
            job = json.load(fh)
        stems = separate(job)
        emit("done", stems=stems)
        return 0
    except Exception as exc:  # noqa: BLE001
        emit("log", message=traceback.format_exc())
        emit("error", message=f"{type(exc).__name__}: {exc}")
        return 1


if __name__ == "__main__":
    os.environ.setdefault("PYTHONUNBUFFERED", "1")
    sys.exit(main())
