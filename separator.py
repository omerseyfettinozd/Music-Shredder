import sys
import subprocess
import os

class Separator:
    def __init__(self, model_name="htdemucs"):
        self.model_name = model_name

    def separate_audio(self, input_path, output_dir):
        """
        Separates audio into 4 stems using Demucs.
        Returns the path to the folder containing stems.
        """
        # Determine python executable (prefer portable env if exists)
        base_path = os.path.dirname(os.path.abspath(__file__))
        portable_python = os.path.join(base_path, "python_env", "python.exe")
        
        if os.path.exists(portable_python):
             # Ensure demucs is actually installed there?
             # We assume if env exists, it's good.
             python_exe = portable_python
        else:
            # Fallback to system, but if we are here it's likely broken for 3.14
            # So let's warn if we are on 3.14 and no portable found
            if sys.version_info >= (3, 13):
                 raise Exception("Portable Python environment not found! Please run 'setup.bat' to fix this.")
            python_exe = sys.executable

        # Demucs command: python -m demucs -n htdemucs -o output_dir input_path
        # -n htdemucs_ft : Fine-tuned model (better quality usually)
        # --shifts 2 : apply shift trick to improve quality (slower)
        cmd = [
            python_exe,
            "-m", "demucs",
            "-n", "htdemucs_ft",
            "--shifts", "2",
            "-o", output_dir,
            input_path
        ]
        
        # This is a heavy blocking operation
        process = subprocess.Popen(
            cmd,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            creationflags=subprocess.CREATE_NO_WINDOW if os.name == 'nt' else 0
        )
        
        stdout, stderr = process.communicate()
        
        if process.returncode != 0:
            raise Exception(f"Demucs Error: {stderr}")

        # Demucs structure: output_dir/htdemucs_ft/song_name/stems...
        filename = os.path.basename(input_path)
        name, _ = os.path.splitext(filename)
        # Model name might need to be dynamic if I change it, hardcoding for now
        final_output = os.path.join(output_dir, "htdemucs_ft", name)

        if not os.path.exists(final_output):
             # Fallback check for htdemucs if ft failed or defaulted
             final_output = os.path.join(output_dir, "htdemucs", name)
        
        # Post-Processing: Rename and Mix
        self.post_process(final_output)

        return final_output

    def post_process(self, stem_folder):
        """
        Renames 'other' to 'instrumental' and creates a 'beat' mix.
        """
        import shutil
        
        # 1. Rename other -> instrumental
        other_path = os.path.join(stem_folder, "other.wav")
        inst_path = os.path.join(stem_folder, "instrumental.wav") # Renaming per user request
        
        if os.path.exists(other_path):
            if os.path.exists(inst_path):
                os.remove(inst_path)
            os.rename(other_path, inst_path)

        # 2. Create 'beat' mix (Drums + Bass + Instrumental)
        # 2. Create 'beat' mix (Drums + Bass + Instrumental)
        # Optimization: Use FFmpeg directly to avoid checking pydub/memory usage
        drums = os.path.join(stem_folder, "drums.wav")
        bass = os.path.join(stem_folder, "bass.wav")
        inst = os.path.join(stem_folder, "instrumental.wav")
        beat = os.path.join(stem_folder, "beat.wav")
        
        if os.path.exists(drums) and os.path.exists(bass) and os.path.exists(inst):
            try:
                # ffmpeg command to mix 3 inputs
                # -filter_complex amix=inputs=3:duration=first:dropout_transition=0
                cmd = [
                    "ffmpeg", "-y",
                    "-i", drums,
                    "-i", bass,
                    "-i", inst,
                    "-filter_complex", "amix=inputs=3:duration=first:dropout_transition=0",
                    beat
                ]
                subprocess.run(
                    cmd,
                    stdout=subprocess.PIPE, 
                    stderr=subprocess.PIPE,
                    check=True,
                    creationflags=subprocess.CREATE_NO_WINDOW if os.name == 'nt' else 0
                )
            except Exception as e:
                print(f"FFmpeg mixing failed: {e}")
        else:
            print("Skipping mix: One or more stems missing.")
