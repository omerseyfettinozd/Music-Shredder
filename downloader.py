import os
import yt_dlp

class Downloader:
    def __init__(self, output_dir="temp"):
        self.output_dir = output_dir
        if not os.path.exists(output_dir):
            os.makedirs(output_dir)

    def download_audio(self, url, progress_hook=None):
        """
        Downloads best audio from YouTube URL.
        Returns the path to the downloaded file.
        """
        # Check for local ffmpeg
        base_path = os.path.dirname(os.path.abspath(__file__))
        local_ffmpeg = os.path.join(base_path, 'bin', 'ffmpeg.exe')
        
        ffmpeg_location = None
        if os.path.exists(local_ffmpeg):
            ffmpeg_location = os.path.dirname(local_ffmpeg) # yt-dlp expects the folder or executable

        ydl_opts = {
            'format': 'bestaudio/best',
            'outtmpl': os.path.join(self.output_dir, '%(title)s.%(ext)s'),
            'postprocessors': [{
                'key': 'FFmpegExtractAudio',
                'preferredcodec': 'wav',
            }],
            'progress_hooks': [progress_hook] if progress_hook else [],
            'quiet': True,
            'no_warnings': True
        }
        
        if ffmpeg_location:
            ydl_opts['ffmpeg_location'] = ffmpeg_location

        with yt_dlp.YoutubeDL(ydl_opts) as ydl:
            info = ydl.extract_info(url, download=True)
            filename = ydl.prepare_filename(info)
            # define the final filename after post-processing (wav)
            final_filename = os.path.splitext(filename)[0] + '.wav'
            return final_filename
