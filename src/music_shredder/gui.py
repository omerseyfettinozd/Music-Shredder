from __future__ import annotations

import os
import queue
import subprocess
import sys
import threading
import tkinter.messagebox as msgbox
from pathlib import Path

import customtkinter as ctk

from music_shredder.config import VALID_FORMATS, AppConfig
from music_shredder.pipeline import ShredRequest, ShredResult, run_pipeline
from music_shredder.separator import PRESETS
from music_shredder.tools import check_environment

ctk.set_appearance_mode("Dark")
ctk.set_default_color_theme("blue")


class MusicShredderApp(ctk.CTk):
    def __init__(self) -> None:
        super().__init__()
        self.config_data = AppConfig.load()
        self.event_queue: queue.Queue[tuple[str, object]] = queue.Queue()
        self.cancel_event = threading.Event()
        self.worker_thread: threading.Thread | None = None
        self.last_output_folder: Path | None = None

        self.title("Music Shredder v2.0")
        self.geometry("760x590")
        self.minsize(680, 520)
        self.configure(fg_color="#0F141E")

        self.grid_columnconfigure(0, weight=1)
        self.grid_rowconfigure(4, weight=1)

        self._build_header()
        self._build_source_card()
        self._build_options_card()
        self._build_progress_card()
        self._build_log_card()

        self.protocol("WM_DELETE_WINDOW", self._on_close)
        self._report_environment()
        self.after(80, self._poll_events)

    def _build_header(self) -> None:
        header = ctk.CTkFrame(self, fg_color="transparent")
        header.grid(row=0, column=0, padx=22, pady=(18, 8), sticky="ew")
        header.grid_columnconfigure(0, weight=1)

        ctk.CTkLabel(
            header,
            text="MUSIC SHREDDER",
            font=("Roboto", 22, "bold"),
            text_color="#ECF1F8",
        ).grid(row=0, column=0, sticky="w")

        ctk.CTkLabel(
            header,
            text="AI Stem Separator & Audio Converter (Demucs + FFmpeg)",
            font=("Roboto", 12),
            text_color="#8E9CB2",
        ).grid(row=1, column=0, sticky="w")

    def _build_source_card(self) -> None:
        card = ctk.CTkFrame(
            self,
            fg_color="#182030",
            corner_radius=12,
            border_width=1,
            border_color="#2A364E",
        )
        card.grid(row=1, column=0, padx=22, pady=6, sticky="ew")
        card.grid_columnconfigure(1, weight=1)

        self.source_mode = ctk.StringVar(value="url")
        seg = ctk.CTkSegmentedButton(
            card,
            values=["YouTube / URL", "Local File"],
            command=self._on_source_mode_change,
            selected_color="#2563EB",
            unselected_color="#111723",
        )
        seg.set("YouTube / URL")
        seg.grid(row=0, column=0, columnspan=3, padx=14, pady=(12, 8), sticky="w")

        self.entry_source = ctk.CTkEntry(
            card,
            placeholder_text="Paste YouTube or audio URL here...",
            height=36,
            fg_color="#101622",
            border_color="#2F3D58",
        )
        self.entry_source.grid(row=1, column=0, columnspan=2, padx=(14, 8), pady=4, sticky="ew")

        self.btn_pick_file = ctk.CTkButton(
            card,
            text="Pick Audio",
            width=105,
            height=36,
            fg_color="#25324A",
            hover_color="#324364",
            command=self._pick_local_file,
        )
        self.btn_pick_file.grid(row=1, column=2, padx=(0, 14), pady=4)
        self.btn_pick_file.grid_remove()

        self.entry_dir = ctk.CTkEntry(
            card,
            placeholder_text="Output directory",
            height=34,
            fg_color="#101622",
            border_color="#2F3D58",
        )
        self.entry_dir.insert(0, self.config_data.output_dir)
        self.entry_dir.grid(row=2, column=0, columnspan=2, padx=(14, 8), pady=(4, 12), sticky="ew")

        ctk.CTkButton(
            card,
            text="Output Folder",
            width=105,
            height=34,
            fg_color="#25324A",
            hover_color="#324364",
            command=self._browse_output_dir,
        ).grid(row=2, column=2, padx=(0, 14), pady=(4, 12))

    def _build_options_card(self) -> None:
        card = ctk.CTkFrame(
            self,
            fg_color="#182030",
            corner_radius=12,
            border_width=1,
            border_color="#2A364E",
        )
        card.grid(row=2, column=0, padx=22, pady=6, sticky="ew")
        card.grid_columnconfigure(3, weight=1)

        ctk.CTkLabel(card, text="Quality / Stems:", text_color="#8E9CB2").grid(
            row=0, column=0, padx=(14, 6), pady=12
        )

        self.preset_labels = {p.label: p.id for p in PRESETS.values()}
        preset_names = list(self.preset_labels.keys())
        current_label = PRESETS[self.config_data.preset].label

        self.combo_preset = ctk.CTkComboBox(
            card,
            values=preset_names,
            width=245,
            fg_color="#101622",
            border_color="#2F3D58",
        )
        self.combo_preset.set(current_label)
        self.combo_preset.grid(row=0, column=1, padx=6, pady=12)

        ctk.CTkLabel(card, text="Format:", text_color="#8E9CB2").grid(
            row=0, column=2, padx=(14, 6), pady=12
        )
        self.combo_format = ctk.CTkComboBox(
            card,
            values=list(VALID_FORMATS),
            width=90,
            fg_color="#101622",
            border_color="#2F3D58",
        )
        self.combo_format.set(self.config_data.output_format)
        self.combo_format.grid(row=0, column=3, padx=6, pady=12, sticky="w")

        self.btn_start = ctk.CTkButton(
            card,
            text="Shred Audio",
            width=125,
            height=36,
            font=("Roboto", 13, "bold"),
            fg_color="#0EA5E9",
            hover_color="#0284C7",
            command=self._start_process,
        )
        self.btn_start.grid(row=0, column=4, padx=(8, 14), pady=12)

    def _build_progress_card(self) -> None:
        frame = ctk.CTkFrame(
            self,
            fg_color="#182030",
            corner_radius=12,
            border_width=1,
            border_color="#2A364E",
        )
        frame.grid(row=3, column=0, padx=22, pady=6, sticky="ew")
        frame.grid_columnconfigure(0, weight=1)

        self.lbl_status = ctk.CTkLabel(
            frame,
            text="Ready",
            text_color="#38E0D2",
            font=("Roboto", 12, "bold"),
        )
        self.lbl_status.grid(row=0, column=0, padx=14, pady=(10, 4), sticky="w")

        self.btn_cancel = ctk.CTkButton(
            frame,
            text="Cancel",
            width=80,
            height=26,
            fg_color="#991B1B",
            hover_color="#B91C1C",
            state="disabled",
            command=self._cancel_process,
        )
        self.btn_cancel.grid(row=0, column=1, padx=(6, 6), pady=(10, 4))

        self.btn_open_out = ctk.CTkButton(
            frame,
            text="Open Output",
            width=100,
            height=26,
            fg_color="#25324A",
            hover_color="#324364",
            state="disabled",
            command=self._open_output_folder,
        )
        self.btn_open_out.grid(row=0, column=2, padx=(0, 14), pady=(10, 4))

        self.progress_bar = ctk.CTkProgressBar(frame, height=10, progress_color="#38E0D2")
        self.progress_bar.set(0.0)
        self.progress_bar.grid(row=1, column=0, columnspan=3, padx=14, pady=(4, 12), sticky="ew")

    def _build_log_card(self) -> None:
        self.textbox_log = ctk.CTkTextbox(
            self,
            fg_color="#101622",
            border_width=1,
            border_color="#2A364E",
            text_color="#CBD5E1",
            font=("Consolas", 11),
        )
        self.textbox_log.grid(row=4, column=0, padx=22, pady=(6, 18), sticky="nsew")

    def _report_environment(self) -> None:
        status = check_environment()
        self._append_log("Music Shredder v2.0 ready.")
        self._append_log(f"FFmpeg: {status.ffmpeg_path or 'NOT FOUND'}")
        self._append_log(f"yt-dlp: {'OK' if status.yt_dlp_available else 'NOT FOUND'}")
        demucs_state = (
            "OK" if status.demucs_available else "NOT FOUND (install with: pip install .[ai])"
        )
        self._append_log(f"Demucs: {demucs_state}")

    def _on_source_mode_change(self, value: str) -> None:
        is_local = value == "Local File"
        self.source_mode.set("local" if is_local else "url")
        self.entry_source.delete(0, "end")
        if is_local:
            self.entry_source.configure(placeholder_text="Select a local audio/video file...")
            self.btn_pick_file.grid()
        else:
            self.entry_source.configure(placeholder_text="Paste YouTube or audio URL here...")
            self.btn_pick_file.grid_remove()

    def _pick_local_file(self) -> None:
        path = ctk.filedialog.askopenfilename(
            title="Select Audio File",
            filetypes=[
                ("Audio/Video", "*.wav *.mp3 *.flac *.m4a *.ogg *.mp4 *.mkv"),
                ("All Files", "*.*"),
            ],
        )
        if path:
            self.entry_source.delete(0, "end")
            self.entry_source.insert(0, path)

    def _browse_output_dir(self) -> None:
        directory = ctk.filedialog.askdirectory()
        if directory:
            self.entry_dir.delete(0, "end")
            self.entry_dir.insert(0, directory)

    def _append_log(self, msg: str) -> None:
        self.textbox_log.insert("end", msg + "\n")
        self.textbox_log.see("end")

    def _start_process(self) -> None:
        source = self.entry_source.get().strip()
        output_dir = self.entry_dir.get().strip()
        is_local = self.source_mode.get() == "local"

        if not source:
            msgbox.showerror("Error", "Please provide a URL or select a local file.")
            return
        if not output_dir:
            msgbox.showerror("Error", "Please select an output directory.")
            return

        preset_id = self.preset_labels.get(self.combo_preset.get(), "standard_4stem")
        fmt = self.combo_format.get()

        self.config_data.output_dir = output_dir
        self.config_data.output_format = fmt
        self.config_data.preset = preset_id
        self.config_data.sanitize()
        self.config_data.save()

        self.cancel_event.clear()
        self.btn_start.configure(state="disabled", text="Working...")
        self.btn_cancel.configure(state="normal")
        self.btn_open_out.configure(state="disabled")
        self.progress_bar.set(0.0)
        self._append_log(f"--- Starting ({preset_id}, .{fmt}) ---")

        request = ShredRequest(
            source=source,
            is_local_file=is_local,
            output_dir=Path(output_dir),
            output_format=fmt,
            preset=preset_id,
        )
        self.worker_thread = threading.Thread(
            target=self._run_worker,
            args=(request,),
            daemon=True,
        )
        self.worker_thread.start()

    def _run_worker(self, request: ShredRequest) -> None:
        try:
            result = run_pipeline(
                request,
                on_progress=lambda pct, msg: self.event_queue.put(("progress", (pct, msg))),
                cancel_event=self.cancel_event,
            )
            self.event_queue.put(("done", result))
        except Exception as exc:
            self.event_queue.put(("error", str(exc)))

    def _cancel_process(self) -> None:
        self.cancel_event.set()
        self.btn_cancel.configure(state="disabled")
        self.lbl_status.configure(text="Cancelling...", text_color="#FAB248")
        self._append_log("Cancellation requested...")

    def _open_output_folder(self) -> None:
        target = self.last_output_folder or Path(self.entry_dir.get().strip())
        if not target.exists():
            return
        if sys.platform.startswith("win"):
            os.startfile(str(target))  # type: ignore[attr-defined]
        elif sys.platform == "darwin":
            subprocess.Popen(["open", str(target)])
        else:
            subprocess.Popen(["xdg-open", str(target)])

    def _poll_events(self) -> None:
        last_msg = ""
        while not self.event_queue.empty():
            kind, payload = self.event_queue.get_nowait()
            if kind == "progress":
                pct, msg = payload  # type: ignore[misc]
                self.progress_bar.set(float(pct) / 100.0)
                self.lbl_status.configure(text=msg, text_color="#38E0D2")
                if msg != last_msg:
                    self._append_log(f"[{pct:5.1f}%] {msg}")
                    last_msg = msg
            elif kind == "done":
                result: ShredResult = payload  # type: ignore[assignment]
                self.last_output_folder = result.stem_folder
                self.progress_bar.set(1.0)
                self.lbl_status.configure(text="Completed!", text_color="#4ADE80")
                self._append_log(f"Stems saved to: {result.stem_folder}")
                self._reset_buttons(open_enabled=True)
            elif kind == "error":
                self.lbl_status.configure(text="Error / Cancelled", text_color="#F87171")
                self._append_log(f"ERROR: {payload}")
                self._reset_buttons(open_enabled=False)

        self.after(80, self._poll_events)

    def _reset_buttons(self, open_enabled: bool) -> None:
        self.btn_start.configure(state="normal", text="Shred Audio")
        self.btn_cancel.configure(state="disabled")
        self.btn_open_out.configure(state="normal" if open_enabled else "disabled")

    def _on_close(self) -> None:
        self.cancel_event.set()
        self.destroy()


def launch_gui() -> None:
    app = MusicShredderApp()
    app.mainloop()
