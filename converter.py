import os
import subprocess
import shutil

class Converter:
    @staticmethod
    def get_ffmpeg_path():
        """Attempts to locate ffmpeg."""
        # Check local bin first
        base_path = os.path.dirname(os.path.abspath(__file__))
        local_ffmpeg = os.path.join(base_path, 'bin', 'ffmpeg.exe')
        if os.path.exists(local_ffmpeg):
            return local_ffmpeg
            
        return shutil.which("ffmpeg")

    @staticmethod
    def convert_to_format(input_path, output_format, output_dir=None):
        """
        Converts audio file to specified format (wav, flac, mp3, m4a).
        Returns the path to the converted file.
        """
        if not output_dir:
            output_dir = os.path.dirname(input_path)
            
        filename = os.path.basename(input_path)
        name, _ = os.path.splitext(filename)
        output_path = os.path.join(output_dir, f"{name}.{output_format}")

        if input_path == output_path:
            return output_path

        ffmpeg_exe = Converter.get_ffmpeg_path() or "ffmpeg"

        # FFmpeg command
        cmd = [
            ffmpeg_exe, "-y", "-i", input_path,
            output_path
        ]
        
        # Suppress logging unless error
        subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True)
        return output_path

    @staticmethod
    def convert_folder(input_folder, output_format):
        """Converts all audio files in a folder to a format."""
        converted_files = []
        for file in os.listdir(input_folder):
            if file.endswith((".wav", ".mp3", ".flac", ".m4a")):
                path = os.path.join(input_folder, file)
                converted_files.append(Converter.convert_to_format(path, output_format))
        return converted_files
