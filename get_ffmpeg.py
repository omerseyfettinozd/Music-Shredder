import os
import io
import zipfile
import shutil
import urllib.request
import sys

def download_ffmpeg():
    # URL for a reliable Windows build (Gyan.dev essentials)
    URL = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
    
    base_path = os.path.dirname(os.path.abspath(__file__))
    bin_dir = os.path.join(base_path, "bin")
    
    if os.path.exists(bin_dir) and os.path.exists(os.path.join(bin_dir, "ffmpeg.exe")):
        print("FFmpeg already exists in ./bin")
        return

    print(f"Downloading FFmpeg from {URL}...")
    print("This may take a minute...")
    
    try:
        with urllib.request.urlopen(URL) as response:
            with zipfile.ZipFile(io.BytesIO(response.read())) as z:
                # Find the bin folder in the zip
                bin_members = [f for f in z.namelist() if f.endswith(('ffmpeg.exe', 'ffprobe.exe'))]
                
                if not bin_members:
                    print("Error: Could not find ffmpeg.exe in the zip file.")
                    return

                if not os.path.exists(bin_dir):
                    os.makedirs(bin_dir)

                print("Extracting files...")
                for member in bin_members:
                    # Extract to bin_dir, flattening the structure
                    filename = os.path.basename(member)
                    source = z.open(member)
                    target = open(os.path.join(bin_dir, filename), "wb")
                    with source, target:
                        shutil.copyfileobj(source, target)
    
        print(f"FFmpeg successfully installed to {bin_dir}")
        
    except Exception as e:
        print(f"Failed to download/install FFmpeg: {e}")
        print("Please install FFmpeg manually or try again.")

if __name__ == "__main__":
    download_ffmpeg()
