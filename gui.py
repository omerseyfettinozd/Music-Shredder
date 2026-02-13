import customtkinter as ctk
import threading
import os
import sys
from downloader import Downloader
from separator import Separator
from converter import Converter
import tkinter.messagebox as msgbox

# Add local bin to PATH for FFmpeg
base_path = os.path.dirname(os.path.abspath(__file__))
bin_path = os.path.join(base_path, 'bin')
if os.path.exists(bin_path):
    os.environ["PATH"] = bin_path + os.pathsep + os.environ["PATH"]

ctk.set_appearance_mode("Dark")
ctk.set_default_color_theme("blue")

class App(ctk.CTk):
    def __init__(self):
        super().__init__()

        self.title("Music Shredder")
        self.geometry("700x500")
        
        # Grid layout
        self.grid_columnconfigure(0, weight=1)
        self.grid_rowconfigure(3, weight=1)

        # Title
        self.label_title = ctk.CTkLabel(self, text="Music Shredder", font=("Roboto", 24, "bold"))
        self.label_title.grid(row=0, column=0, padx=20, pady=(20, 10))

        # URL Input
        self.entry_url = ctk.CTkEntry(self, placeholder_text="Paste YouTube Link Here...", width=500, height=40)
        self.entry_url.grid(row=1, column=0, padx=20, pady=10)

        # Output Directory Selection
        self.frame_dir = ctk.CTkFrame(self, fg_color="transparent")
        self.frame_dir.grid(row=2, column=0, padx=20, pady=5)
        
        self.entry_dir = ctk.CTkEntry(self.frame_dir, placeholder_text="Output Directory", width=400)
        self.entry_dir.pack(side="left", padx=(0, 10))
        self.entry_dir.insert(0, os.path.join(os.getcwd(), "MusicOutput"))

        self.btn_browse = ctk.CTkButton(self.frame_dir, text="Browse", width=90, command=self.browse_dir)
        self.btn_browse.pack(side="left")

        # Options Frame
        self.frame_options = ctk.CTkFrame(self)
        self.frame_options.grid(row=3, column=0, padx=20, pady=10)
        
        self.label_format = ctk.CTkLabel(self.frame_options, text="Output Format:")
        self.label_format.pack(side="left", padx=10)
        
        self.combo_format = ctk.CTkComboBox(self.frame_options, values=["mp3", "wav", "flac", "m4a"])
        self.combo_format.pack(side="left", padx=10)
        self.combo_format.set("mp3")

        self.btn_start = ctk.CTkButton(self.frame_options, text="Separate Audio", command=self.start_process, font=("Roboto", 14, "bold"), fg_color="#1f538d")
        self.btn_start.pack(side="left", padx=20)

        # Console Output
        self.textbox_log = ctk.CTkTextbox(self, width=650, height=200)
        self.textbox_log.grid(row=4, column=0, padx=20, pady=20)
        self.textbox_log.insert("0.0", "Music Shredder Ready...\n")
        
        self.downloader = Downloader()
        self.separator = Separator()

    def browse_dir(self):
        directory = ctk.filedialog.askdirectory()
        if directory:
            self.entry_dir.delete(0, "end")
            self.entry_dir.insert(0, directory)

    def log(self, message):
        self.textbox_log.insert("end", message + "\n")
        self.textbox_log.see("end")

    def start_process(self):
        url = self.entry_url.get()
        output_dir = self.entry_dir.get()

        if not url:
            msgbox.showerror("Error", "Please enter a valid URL")
            return
            
        if not output_dir:
            msgbox.showerror("Error", "Please select an output directory")
            return
            
        if not os.path.exists(output_dir):
            try:
                os.makedirs(output_dir)
            except Exception as e:
                msgbox.showerror("Error", f"Could not create directory: {e}")
                return
        
        fmt = self.combo_format.get()
        self.btn_start.configure(state="disabled", text="Processing...")
        
        # Start thread
        thread = threading.Thread(target=self.process_thread, args=(url, fmt, output_dir))
        thread.start()

    def process_thread(self, url, fmt, output_dir):
        try:
            self.log(f"Starting download for: {url}")
            
            # Update downloader output dir
            self.downloader.output_dir = os.path.join(output_dir, "temp_downloads")
            if not os.path.exists(self.downloader.output_dir):
                os.makedirs(self.downloader.output_dir)

            # 1. Download
            downloaded_file = self.downloader.download_audio(url, progress_hook=lambda d: self.log(f"Downloading: {d['status']}") if d['status'] == 'finished' else None)
            self.log(f"Download complete: {downloaded_file}")
            
            # 2. Separate
            self.log("Starting separation (this may take a while)...")
            # Separator outputs to a subfolder
            separated_folder = self.separator.separate_audio(downloaded_file, output_dir)
            self.log(f"Separation complete. Stems at: {separated_folder}")
            
            # 3. Convert (if format is not wav)
            self.log(f"Converting stems to {fmt}...")
            converted_files = Converter.convert_folder(separated_folder, fmt)
            
            self.log("All done!")
            self.log(f"Output files located in: {separated_folder}")
            
        except Exception as e:
            self.log(f"ERROR: {str(e)}")
            import traceback
            traceback.print_exc()
        finally:
            self.btn_start.configure(state="normal", text="Separate Audio")

if __name__ == "__main__":
    app = App()
    app.mainloop()
