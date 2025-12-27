# PS5 Controller Battery Monitor

A lightweight system tray application that displays the battery level of connected PS5 DualSense controllers.

## Features

- 🎮 **System Tray Icon**: Minimal interface with system tray integration
- 📊 **Battery Overlay**: Small, always-on-top display showing battery percentage in the top-right corner
- 🎯 **Fullscreen Compatible**: Overlay appears even over fullscreen games
- 🔄 **Auto-Update**: Battery levels refresh every 2 seconds
- 💻 **Cross-Platform**: Works on Windows and Linux

## Requirements

- Python 3.7+
- PyQt5
- hidapi

## Installation

1. Install Python dependencies:

```bash
pip install -r requirements.txt
```

### Windows-Specific Setup

On Windows, you may need to install the hidapi backend:

```bash
pip install hidapi
```

### Linux-Specific Setup

On Linux, you may need to install additional system packages:

```bash
# Ubuntu/Debian
sudo apt-get install libhidapi-hidraw0 libhidapi-libusb0

# Fedora
sudo dnf install hidapi

# Arch
sudo pacman -S hidapi
```

You may also need to add udev rules for PS5 controller access:

```bash
sudo nano /etc/udev/rules.d/99-ps5-controller.rules
```

Add this line:
```
KERNEL=="hidraw*", ATTRS{idVendor}=="054c", ATTRS{idProduct}=="0ce6", MODE="0666"
```

Then reload udev rules:
```bash
sudo udevadm control --reload-rules
sudo udevadm trigger
```

## Usage

### Running on Windows (Recommended)

This application should be run using **Windows Python**, not from WSL:

1. Install Python for Windows from [python.org](https://www.python.org/downloads/)
2. Open **PowerShell** or **Command Prompt** (not WSL/Ubuntu terminal)
3. Navigate to your project folder:
   ```cmd
   cd "C:\workspace\Nova pasta"
   ```
4. Install dependencies:
   ```cmd
   py -m pip install -r requirements.txt
   ```
5. Run the application:
   ```cmd
   py ps5_battery_monitor.py
   ```

### Running on Native Linux

If you're on a native Linux system (not WSL):

```bash
python3 ps5_battery_monitor.py
```

### Running in WSL (Advanced)

If you need to run from WSL, you'll need an X server:

1. Install [VcXsrv](https://sourceforge.net/projects/vcxsrv/) or X410 on Windows
2. Launch the X server
3. In WSL, set the DISPLAY variable:
   ```bash
   export DISPLAY=:0
   ```
4. Then run:
   ```bash
   python3 ps5_battery_monitor.py
   ```

**Note**: For best performance and compatibility on Windows, always use Windows Python directly.

The application will:
1. Start minimized to the system tray
2. Display a battery overlay in the top-right corner of your screen
3. Update the battery level automatically every 2 seconds

### System Tray Menu

Right-click the system tray icon to access:
- **Hide/Show Overlay**: Toggle the battery overlay visibility
- **Refresh Now**: Manually refresh battery levels
- **Exit**: Close the application

## Features Details

### Overlay Display

- Shows battery percentage for connected PS5 controllers
- Positioned in the top-right corner with a small margin
- Semi-transparent background for minimal visual interference
- Always stays on top, even over fullscreen applications and games
- Click-through enabled (won't interfere with mouse clicks)

### Multiple Controllers

If multiple PS5 controllers are connected, the overlay will show:
```
🎮 P1: 85% | P2: 92%
```

### Battery Status

- **Connected**: Shows percentage (0-100%)
- **No Controller**: Displays "No Controller"
- **Unknown**: Shows "--" if battery level cannot be read

## Troubleshooting

### Windows

- Ensure the PS5 controller is connected via Bluetooth or USB
- The application needs to be running with normal user privileges (no admin required)
- If battery level shows as "--", try reconnecting the controller

### Linux

- Make sure you have the proper udev rules (see Linux-Specific Setup)
- Run with `sudo python ps5_battery_monitor.py` if you encounter permission errors
- Some desktop environments might not support system tray icons (use a tray extension)

### Battery Reading Issues

The PS5 DualSense controller battery reading can vary based on:
- Connection method (Bluetooth vs USB)
- Controller firmware version
- OS drivers

If you consistently get "--" for battery:
1. Try connecting via USB instead of Bluetooth (or vice versa)
2. Update your controller firmware via PS5 console
3. Check if the controller is properly paired

## Technical Details

### Battery Data Source

The application reads battery data from the PS5 DualSense controller using the HID API:
- **Vendor ID**: 0x054C (Sony)
- **Product ID**: 0x0CE6 (DualSense)
- Battery level is extracted from HID feature reports or input reports

### Overlay Implementation

The overlay uses PyQt5 with:
- `Qt.WindowStaysOnTopHint`: Keeps window above all others
- `Qt.FramelessWindowHint`: Removes window decorations
- `Qt.WindowTransparentForInput`: Makes overlay click-through
- `Qt.WA_TranslucentBackground`: Enables transparency

## Known Limitations

- Battery reading accuracy may vary (typically ±5%)
- Some controller states (charging, charging complete) might not be detected
- The overlay may not appear over some anti-cheat protected games
- On Linux, system tray support depends on desktop environment

## License

This is a free and open-source project. Feel free to modify and distribute.

## Contributing

Suggestions and improvements are welcome!
