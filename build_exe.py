"""
Script to build PS5 Battery Monitor as a Windows executable
"""
import os
import sys
import subprocess
import shutil


def prepare_icon():
    """Prepare icon file for the executable"""
    # Check if icon.png exists
    if os.path.exists("icon.png"):
        print("✓ Icon file found: icon.png")
        
        # Try to convert to .ico using PIL if available
        try:
            from PIL import Image
            print("Converting icon.png to icon.ico...")
            img = Image.open("icon.png")
            img.save("icon.ico", format="ICO", sizes=[(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (16, 16)])
            print("✓ Icon converted to .ico format")
            return "icon.ico"
        except ImportError:
            print("⚠ PIL not available, using PNG icon")
            print("  For better results, install: pip install pillow")
            return "icon.png"
        except Exception as e:
            print(f"⚠ Could not convert icon: {e}")
            return "icon.png"
    else:
        print("⚠ No icon.png file found")
        return None

def check_pyinstaller():
    """Check if PyInstaller is installed"""
    try:
        import PyInstaller
        print("✓ PyInstaller found")
        return True
    except ImportError:
        print("✗ PyInstaller not found")
        print("\nInstalling PyInstaller...")
        subprocess.check_call([sys.executable, "-m", "pip", "install", "pyinstaller"])
        print("✓ PyInstaller installed")
        return True

def build_executable():
    """Build the executable using PyInstaller"""
    print("\n" + "="*60)
    print("Building PS5 Battery Monitor Executable")
    print("="*60 + "\n")
    
    # Check PyInstaller
    if not check_pyinstaller():
        return False
    
    # Clean previous builds
    if os.path.exists("build"):
        print("Cleaning build directory...")
        shutil.rmtree("build")
    if os.path.exists("dist"):
        print("Cleaning dist directory...")
        shutil.rmtree("dist")
    if os.path.exists("ps5_battery_monitor.spec"):
        os.remove("ps5_battery_monitor.spec")
    
    print("\nBuilding executable...")
    print("-" * 60)
    
    # Prepare icon file
    icon_file = prepare_icon()
    
    # PyInstaller command (using Python module to avoid PATH issues)
    cmd = [
        sys.executable,                 # Python executable
        "-m", "PyInstaller",            # Run PyInstaller as module
        "--onefile",                    # Single executable file
        "--windowed",                   # No console window
        "--name=PS5BatteryMonitor",     # Output name
        "--clean",                      # Clean cache
    ]
    
    # Add icon if available
    if icon_file:
        cmd.append(f"--icon={icon_file}")
    
    # Add data file to include icon.png in the bundle
    if os.path.exists("icon.png"):
        cmd.append("--add-data=icon.png;.")
    
    # Add hidden imports for modular structure
    cmd.extend([
        "--hidden-import=controllers",
        "--hidden-import=overlay",
        "--hidden-import=settings"
    ])
    
    cmd.append("ps5_battery_monitor.py")
    
    try:
        subprocess.check_call(cmd)
        print("\n" + "="*60)
        print("✓ Build successful!")
        print("="*60)
        print(f"\nExecutable location: dist\\PS5BatteryMonitor.exe")
        print(f"File size: {os.path.getsize('dist/PS5BatteryMonitor.exe') / (1024*1024):.2f} MB")
        print("\nYou can now:")
        print("1. Run: dist\\PS5BatteryMonitor.exe")
        print("2. Copy the .exe file to any Windows PC")
        print("3. No Python installation needed on target PC!")
        print("\nNote: Windows Defender might flag it initially (false positive)")
        print("="*60 + "\n")
        return True
    except subprocess.CalledProcessError as e:
        print(f"\n✗ Build failed: {e}")
        return False

if __name__ == "__main__":
    success = build_executable()
    sys.exit(0 if success else 1)
