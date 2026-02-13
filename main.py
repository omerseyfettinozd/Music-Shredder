import sys
import os

# Fix for portable python import path
current_dir = os.path.dirname(os.path.abspath(__file__))
if current_dir not in sys.path:
    sys.path.insert(0, current_dir)

from gui import App

if __name__ == "__main__":
    app = App()
    app.mainloop()
