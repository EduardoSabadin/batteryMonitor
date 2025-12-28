"""
PS5 Controller Battery Monitor
Displays PS5 controller battery levels in system tray and overlay window
"""
import sys
import os
import platform
import hid
from PyQt5.QtWidgets import (QApplication, QSystemTrayIcon, QMenu, QWidget, 
                              QLabel, QDialog, QVBoxLayout, QHBoxLayout, 
                              QComboBox, QCheckBox, QPushButton, QGroupBox,
                              QColorDialog)
from PyQt5.QtCore import QTimer, Qt, QPoint
from PyQt5.QtGui import QIcon, QPixmap, QPainter, QColor, QFont
from settings import Settings, CONTROLLER_COLORS, get_battery_icon


def load_icon():
    """Load the application icon from icon.png"""
    # Handle PyInstaller bundled path
    if getattr(sys, 'frozen', False):
        # Running as compiled executable
        base_path = sys._MEIPASS
    else:
        # Running as script
        base_path = os.path.dirname(os.path.abspath(__file__))
    
    icon_path = os.path.join(base_path, "icon.png")
    
    if os.path.exists(icon_path):
        return QIcon(icon_path)
    else:
        # Fallback: create a simple icon if file not found
        print(f"Warning: icon.png not found at {icon_path}")
        pixmap = QPixmap(64, 64)
        pixmap.fill(QColor(0, 120, 215))
        return QIcon(pixmap)


class PS5ControllerMonitor:
    """Monitor PS5 controller battery levels"""
    
    # PS5 DualSense Controller IDs
    VENDOR_ID = 0x054C
    PRODUCT_ID = 0x0CE6
    
    def __init__(self):
        self.devices = []
        self.battery_levels = []
    
    def find_controllers(self):
        """Find all connected PS5 controllers"""
        self.devices = []
        try:
            devices = hid.enumerate(self.VENDOR_ID, self.PRODUCT_ID)
            
            # Use path to deduplicate - each physical controller has unique interfaces
            # We prefer Interface 3 (main HID interface) if available
            seen_paths = {}
            for device_info in devices:
                # Create a unique key using path prefix (before interface suffix)
                path = device_info['path'].decode('utf-8') if isinstance(device_info['path'], bytes) else str(device_info['path'])
                # Get base path (remove interface-specific parts)
                base_path = path.split('#')[0] if '#' in path else path.split('&')[0] if '&' in path else path
                
                interface = device_info['interface_number']
                
                # Only use interface 3, -1, or 0
                if interface not in [0, 3, -1]:
                    continue
                
                # If we haven't seen this controller, or this is interface 3 (preferred), use it
                if base_path not in seen_paths or interface == 3:
                    seen_paths[base_path] = device_info
            
            self.devices = list(seen_paths.values())
            
        except Exception as e:
            print(f"Error finding controllers: {e}")
        
        return len(self.devices)
    
    def get_battery_levels(self):
        """Get battery levels from all connected controllers"""
        self.battery_levels = []
        self.is_wireless = []  # Track if each controller is wireless
        
        for device_info in self.devices:
            battery_percent = -1
            wireless = False
            try:
                device = hid.device()
                device.open_path(device_info['path'])
                
                # Read data
                try:
                    data = device.read(78, timeout_ms=100)
                    if data and len(data) >= 64:
                        interface_num = device_info.get('interface_number', -1)
                        report_id = data[0]
                        
                        # Determine battery byte location based on connection type:
                        # 1. Wireless Bluetooth: Report 0x31, battery at byte 54
                        # 2. USB cable (interface 0): Report 0x01, battery at byte 52
                        # 3. USB cable (interface 3/BT): Report 0x01, battery at byte 53
                        
                        if report_id == 0x31:
                            # True wireless Bluetooth
                            battery_raw = data[54] & 0x0F
                            wireless = True
                        elif interface_num == 0:
                            # USB native interface
                            battery_raw = data[52] & 0x0F
                            wireless = False
                        else:
                            # USB cable on Bluetooth interface (interface 3 or -1)
                            battery_raw = data[53] & 0x0F
                            wireless = False
                        
                        if 0 <= battery_raw <= 10:
                            battery_percent = battery_raw * 10
                        
                except:
                    pass
                
                device.close()
            except Exception as e:
                pass
            
            self.battery_levels.append(battery_percent)
            self.is_wireless.append(wireless)
        
        return self.battery_levels


class OverlayWindow(QWidget):
    """Transparent overlay window showing battery percentage"""
    
    def __init__(self, settings):
        super().__init__()
        self.settings = settings
        self.battery_text = "No Controller"
        self.controller_count = 0
        self.battery_levels = []
        self.is_wireless = []
        self.edit_mode = False
        self.drag_position = None
        self.is_blinking = False
        self.blink_visible = True
        self.original_bg_color = None
        self.flash_bg_color = None
        
        # Timer for blink effect (toggle every 0.5 seconds)
        self.blink_timer = QTimer()
        self.blink_timer.timeout.connect(self.toggle_blink)
        
        # Timer for blink duration (stop after 10 seconds)
        self.blink_duration_timer = QTimer()
        self.blink_duration_timer.timeout.connect(self.stop_blinking)
        self.blink_duration_timer.setSingleShot(True)
        
        # Timer for blink interval (start blinking every 2 minutes)
        self.blink_interval_timer = QTimer()
        self.blink_interval_timer.timeout.connect(self.check_low_battery)
        self.blink_interval_timer.start(120000)  # 2 minutes
        
        self.init_ui()
    
    def init_ui(self):
        """Initialize the overlay window"""
        # Make window frameless and always on top with stronger flags
        self.base_flags = (
            Qt.WindowStaysOnTopHint |
            Qt.FramelessWindowHint |
            Qt.Tool |
            Qt.X11BypassWindowManagerHint  # Helps on Linux
        )
        self.setWindowFlags(self.base_flags)
        
        # Make background transparent
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.setAttribute(Qt.WA_ShowWithoutActivating)
        self.setAttribute(Qt.WA_TransparentForMouseEvents)  # Make it click-through
        self.setAttribute(Qt.WA_NoSystemBackground)
        
        # Timer to periodically force window to top (for fullscreen games)
        self.top_timer = QTimer()
        self.top_timer.timeout.connect(self.force_to_top)
        self.top_timer.start(500)  # Every 500ms for better fullscreen support
        
        # Create main layout
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(5)
        
        # Create label for battery text
        self.label = QLabel(self)
        self.label.setText("Initializing...")
        layout.addWidget(self.label)
        
        self.update_style()
        
        # Position window
        self.position_window()
    
    def get_contrast_color(self, text_color):
        """Calculate a contrasting color based on text color"""
        # Parse the text color (assuming hex format like #RRGGBB)
        if text_color.startswith('#'):
            text_color = text_color[1:]
        
        # Convert to RGB
        r = int(text_color[0:2], 16)
        g = int(text_color[2:4], 16)
        b = int(text_color[4:6], 16)
        
        # Calculate luminance
        luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255
        
        # Return bright color if text is dark, dark color if text is bright
        if luminance < 0.5:
            # Text is dark, use bright warning color (yellow/orange)
            return "#FFD700"  # Gold/yellow
        else:
            # Text is bright, use dark warning color (red)
            return "#FF4444"  # Bright red
    
    def update_style(self):
        """Update label style based on settings"""
        # Get size settings
        size_map = {
            0: (10, 8),   # Small: font 10, padding 8
            1: (14, 12),  # Medium: font 14, padding 12
            2: (18, 16)   # Large: font 18, padding 16
        }
        font_size, padding = size_map.get(self.settings.get("overlay_size"), (14, 12))
        
        # Get color settings
        text_color = self.settings.get("custom_text_color")
        
        # Background settings
        if self.settings.get("show_background"):
            bg_color = self.settings.get("custom_bg_color")
        else:
            bg_color = "transparent"
        
        # Store original colors for blinking
        self.original_bg_color = bg_color
        self.flash_bg_color = self.get_contrast_color(text_color)
        
        # Apply stylesheet
        self.label.setStyleSheet(f"""
            QLabel {{
                color: {text_color};
                background-color: {bg_color};
                border: none;
                border-radius: 6px;
                padding: {padding}px;
                font-size: {font_size}px;
                font-weight: bold;
            }}
        """)
        self.label.setFont(QFont("Arial", font_size, QFont.Bold))
    
    def position_window(self):
        """Position the window based on settings"""
        screen = QApplication.primaryScreen().geometry()
        
        # Check if custom position exists (as percentage)
        custom_x_pct = self.settings.get("overlay_custom_x_pct")
        custom_y_pct = self.settings.get("overlay_custom_y_pct")
        
        if custom_x_pct is not None and custom_y_pct is not None:
            # Convert percentage to absolute position
            x = int(screen.width() * custom_x_pct)
            y = int(screen.height() * custom_y_pct)
            self.move(x, y)
        else:
            # Check for old absolute position settings (migrate them)
            custom_x = self.settings.get("overlay_custom_x")
            custom_y = self.settings.get("overlay_custom_y")
            
            if custom_x is not None and custom_y is not None:
                # Migrate old absolute positions to percentages
                x_pct = custom_x / screen.width() if screen.width() > 0 else 0.8
                y_pct = custom_y / screen.height() if screen.height() > 0 else 0.05
                self.settings.set("overlay_custom_x_pct", x_pct)
                self.settings.set("overlay_custom_y_pct", y_pct)
                # Remove old settings
                self.settings.settings.pop("overlay_custom_x", None)
                self.settings.settings.pop("overlay_custom_y", None)
                self.settings.save()
                self.move(custom_x, custom_y)
            else:
                # Default to top-right corner
                margin = 20
                width = 150
                height = 50
                x = screen.width() - width - margin
                y = margin
                self.setGeometry(x, y, width, height)
    
    def update_battery(self, controllers_count, battery_levels, is_wireless=None):
        """Update battery display"""
        self.controller_count = controllers_count
        self.battery_levels = battery_levels
        if is_wireless is not None:
            self.is_wireless = is_wireless
        
        # Check for low battery immediately when updating
        self.check_low_battery()
        
        # Auto-hide when no controller
        if self.settings.get("auto_hide") and controllers_count == 0:
            self.hide()
            return
        
        # Generate text based on display mode
        display_mode = self.settings.get("display_mode")
        
        if controllers_count == 0:
            if display_mode == 2:  # Icon only
                self.battery_text = "❓"
            else:
                self.battery_text = "🎮 No Controller"
        elif controllers_count == 1:
            level = battery_levels[0]
            if level >= 0:
                icon = get_battery_icon(level)
                if display_mode == 0:  # Percentage only
                    self.battery_text = f"{level}%"
                elif display_mode == 1:  # Icon + percentage
                    self.battery_text = f"{icon} {level}%"
                else:  # Icon only
                    self.battery_text = icon
            else:
                if display_mode == 2:
                    self.battery_text = "❓"
                else:
                    self.battery_text = "--"
        else:
            # Multiple controllers
            text_parts = []
            for i, level in enumerate(battery_levels):
                if level >= 0:
                    icon = get_battery_icon(level)
                    if display_mode == 0:
                        text_parts.append(f"P{i+1}: {level}%")
                    elif display_mode == 1:
                        text_parts.append(f"{icon} P{i+1}: {level}%")
                    else:
                        text_parts.append(f"P{i+1}: {icon}")
                else:
                    text_parts.append(f"P{i+1}: --")
            self.battery_text = " | ".join(text_parts)
        
        self.label.setText(self.battery_text)
        self.label.adjustSize()
        
        # Set window size and position
        self.setFixedSize(self.label.size())
        if not self.edit_mode:
            self.position_window()
        
        # Update style (in case settings changed)
        self.update_style()
        
        # Force window to top and ensure it's visible
        self.raise_()
        self.show()
        self.force_to_top()  # Ensure window stays on top, even over fullscreen
        self.update()  # Force repaint
    
    def check_low_battery(self):
        """Check if any wireless controller has low battery and start blinking"""
        if self.is_blinking or self.edit_mode:
            return
        
        # Check if any wireless controller has battery <= 10%
        for i, (level, wireless) in enumerate(zip(self.battery_levels, self.is_wireless)):
            if wireless and 0 <= level <= 10:
                self.start_blinking()
                break
    
    def start_blinking(self):
        """Start the blink effect for 10 seconds"""
        self.is_blinking = True
        self.blink_visible = True
        self.blink_timer.start(500)  # Toggle every 0.5 seconds
        self.blink_duration_timer.start(10000)  # Stop after 10 seconds
    
    def stop_blinking(self):
        """Stop the blink effect"""
        self.is_blinking = False
        self.blink_timer.stop()
        self.blink_visible = True
        # Restore original style
        self.update_style()
        self.setVisible(True)
    
    def toggle_blink(self):
        """Toggle background color for flash effect"""
        self.blink_visible = not self.blink_visible
        
        # Get current style settings
        size_map = {
            0: (10, 8),   # Small: font 10, padding 8
            1: (14, 12),  # Medium: font 14, padding 12
            2: (18, 16)   # Large: font 18, padding 16
        }
        font_size, padding = size_map.get(self.settings.get("overlay_size"), (14, 12))
        text_color = self.settings.get("custom_text_color")
        
        # Alternate between original background and flash color
        if self.blink_visible:
            bg_color = self.original_bg_color
        else:
            bg_color = self.flash_bg_color
        
        # Apply flashing style
        self.label.setStyleSheet(f"""
            QLabel {{
                color: {text_color};
                background-color: {bg_color};
                border: none;
                border-radius: 6px;
                padding: {padding}px;
                font-size: {font_size}px;
                font-weight: bold;
            }}
        """)
    
    def enable_edit_mode(self):
        """Enable position editing mode"""
        print("Entering edit mode")  # Debug
        self.edit_mode = True
        
        # Stop the top timer temporarily
        self.top_timer.stop()
        
        # Remove all flags that prevent interaction
        self.setAttribute(Qt.WA_TransparentForMouseEvents, False)
        self.setAttribute(Qt.WA_ShowWithoutActivating, False)
        
        # Completely reset window flags for edit mode
        self.setWindowFlags(
            Qt.Window |  # Normal window
            Qt.FramelessWindowHint |
            Qt.WindowStaysOnTopHint
        )
        
        # Remove Windows extended styles that block input
        if platform.system() == 'Windows':
            try:
                import ctypes
                GWL_EXSTYLE = -20
                hwnd = int(self.winId())
                # Get current style and remove transparent/noactivate flags
                current_style = ctypes.windll.user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
                WS_EX_TRANSPARENT = 0x00000020
                WS_EX_NOACTIVATE = 0x08000000
                new_style = current_style & ~WS_EX_TRANSPARENT & ~WS_EX_NOACTIVATE
                ctypes.windll.user32.SetWindowLongW(hwnd, GWL_EXSTYLE, new_style)
                print(f"Windows style changed from {current_style:08x} to {new_style:08x}")
            except Exception as e:
                print(f"Failed to change window style: {e}")
        
        # Add a visible border for edit mode
        self.setStyleSheet(self.label.styleSheet() + "; border: 3px dashed yellow;")
        
        # Update and show
        self.show()
        self.raise_()
        self.activateWindow()
        self.setFocus()
        print("Edit mode enabled, window should be draggable now")  # Debug
    
    def mousePressEvent(self, event):
        """Handle mouse press for dragging"""
        print(f"Mouse press: edit_mode={self.edit_mode}, button={event.button()}")  # Debug
        if self.edit_mode and event.button() == Qt.LeftButton:
            self.drag_position = event.globalPos() - self.frameGeometry().topLeft()
            print(f"Drag started at {self.drag_position}")  # Debug
            event.accept()
        else:
            event.ignore()
    
    def mouseMoveEvent(self, event):
        """Handle mouse move for dragging"""
        if self.edit_mode and event.buttons() == Qt.LeftButton and self.drag_position:
            new_pos = event.globalPos() - self.drag_position
            self.move(new_pos)
            print(f"Moving to {new_pos}")  # Debug
            event.accept()
        else:
            event.ignore()
    
    def mouseReleaseEvent(self, event):
        """Handle mouse release - auto-save position and exit edit mode"""
        print(f"Mouse release: edit_mode={self.edit_mode}")  # Debug
        if self.edit_mode and event.button() == Qt.LeftButton:
            # Save position as percentage of screen size
            pos = self.pos()
            screen = QApplication.primaryScreen().geometry()
            
            # Calculate percentage position
            x_pct = pos.x() / screen.width() if screen.width() > 0 else 0.8
            y_pct = pos.y() / screen.height() if screen.height() > 0 else 0.05
            
            # Clamp values between 0 and 1
            x_pct = max(0.0, min(1.0, x_pct))
            y_pct = max(0.0, min(1.0, y_pct))
            
            print(f"Saving position: {x_pct:.2%}, {y_pct:.2%}")  # Debug
            self.settings.set("overlay_custom_x_pct", x_pct)
            self.settings.set("overlay_custom_y_pct", y_pct)
            self.settings.save()
            
            # Exit edit mode and restore click-through
            self.edit_mode = False
            
            # Restore original window flags
            self.setWindowFlags(self.base_flags)
            
            # Restore attributes
            self.setAttribute(Qt.WA_TransparentForMouseEvents, True)
            self.setAttribute(Qt.WA_ShowWithoutActivating, True)
            self.drag_position = None
            
            # Restart the top timer
            self.top_timer.start(500)
            
            # Restore normal appearance
            self.show()  # Need to show again after changing flags
            self.update_battery(self.controller_count, self.battery_levels)
            print("Edit mode exited")  # Debug
            event.accept()
        else:
            event.ignore()
    
    def force_to_top(self):
        """Force window to stay on top, even over fullscreen applications"""
        if not self.isVisible() or self.edit_mode:
            return
        
        # Windows-specific: Use win32 API to set HWND_TOPMOST
        if platform.system() == 'Windows':
            try:
                import ctypes
                
                # Constants
                HWND_TOPMOST = -1
                SWP_NOMOVE = 0x0002
                SWP_NOSIZE = 0x0001
                SWP_NOACTIVATE = 0x0010
                SWP_SHOWWINDOW = 0x0040
                SWP_NOOWNERZORDER = 0x0200
                
                # Extended window styles
                GWL_EXSTYLE = -20
                WS_EX_TOPMOST = 0x00000008
                WS_EX_LAYERED = 0x00080000
                WS_EX_TRANSPARENT = 0x00000020
                WS_EX_NOACTIVATE = 0x08000000
                
                # Get window handle
                hwnd = int(self.winId())
                
                # Set extended window style
                current_style = ctypes.windll.user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
                new_style = current_style | WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE
                ctypes.windll.user32.SetWindowLongW(hwnd, GWL_EXSTYLE, new_style)
                
                # SetWindowPos to make it topmost
                ctypes.windll.user32.SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER
                )
            except Exception as e:
                pass  # Silently fail if win32 is not available
        else:
            # Fallback for other platforms
            self.raise_()


class SettingsDialog(QDialog):
    """Settings dialog for customization"""
    
    def __init__(self, settings, parent_app=None, parent=None):
        super().__init__(parent)
        self.settings = settings
        self.parent_app = parent_app
        self.setWindowTitle("PS5 Battery Monitor Settings")
        self.setMinimumWidth(400)
        # Set window attribute to prevent app close when dialog closes
        self.setAttribute(Qt.WA_QuitOnClose, False)
        self.init_ui()
    
    def init_ui(self):
        """Initialize the settings dialog UI"""
        layout = QVBoxLayout()
        
        # Display settings group
        display_group = QGroupBox("Display")
        display_layout = QVBoxLayout()
        
        # Display mode
        display_mode_layout = QHBoxLayout()
        display_mode_layout.addWidget(QLabel("Display Mode:"))
        self.display_mode = QComboBox()
        self.display_mode.addItems(["Percentage Only", "Icon + Percentage", "Icon Only"])
        self.display_mode.setCurrentIndex(self.settings.get("display_mode"))
        display_mode_layout.addWidget(self.display_mode)
        display_layout.addLayout(display_mode_layout)
        
        # Size
        size_layout = QHBoxLayout()
        size_layout.addWidget(QLabel("Overlay Size:"))
        self.size_combo = QComboBox()
        self.size_combo.addItems(["Small", "Medium", "Large"])
        self.size_combo.setCurrentIndex(self.settings.get("overlay_size"))
        size_layout.addWidget(self.size_combo)
        display_layout.addLayout(size_layout)
        
        # Position button
        pos_layout = QHBoxLayout()
        self.position_button = QPushButton("Move Overlay Position")
        self.position_button.clicked.connect(self.enable_position_mode)
        pos_layout.addWidget(self.position_button)
        display_layout.addLayout(pos_layout)
        
        pos_help = QLabel("Click to make overlay draggable. Drag to desired position and click Save.")
        pos_help.setWordWrap(True)
        pos_help.setStyleSheet("color: gray; font-size: 10px;")
        display_layout.addWidget(pos_help)
        
        display_group.setLayout(display_layout)
        layout.addWidget(display_group)
        
        # Appearance settings group
        appearance_group = QGroupBox("Appearance")
        appearance_layout = QVBoxLayout()
        
        # Show background
        self.show_bg_check = QCheckBox("Show Background")
        self.show_bg_check.setChecked(self.settings.get("show_background"))
        appearance_layout.addWidget(self.show_bg_check)
        
        # Custom text color
        color_layout = QHBoxLayout()
        color_layout.addWidget(QLabel("Text Color:"))
        self.color_button = QPushButton("Choose Color")
        self.color_button.clicked.connect(self.choose_text_color)
        color_layout.addWidget(self.color_button)
        appearance_layout.addLayout(color_layout)
        
        appearance_group.setLayout(appearance_layout)
        layout.addWidget(appearance_group)
        
        # Behavior settings group
        behavior_group = QGroupBox("Behavior")
        behavior_layout = QVBoxLayout()
        
        # Auto-hide
        self.auto_hide_check = QCheckBox("Hide When No Controller Connected")
        self.auto_hide_check.setChecked(self.settings.get("auto_hide"))
        behavior_layout.addWidget(self.auto_hide_check)
        
        behavior_group.setLayout(behavior_layout)
        layout.addWidget(behavior_group)
        
        # Buttons
        button_layout = QHBoxLayout()
        save_button = QPushButton("Save")
        save_button.clicked.connect(self.save_settings)
        cancel_button = QPushButton("Cancel")
        cancel_button.clicked.connect(self.reject)
        reset_button = QPushButton("Reset to Defaults")
        reset_button.clicked.connect(self.reset_settings)
        
        button_layout.addWidget(reset_button)
        button_layout.addStretch()
        button_layout.addWidget(cancel_button)
        button_layout.addWidget(save_button)
        
        layout.addLayout(button_layout)
        self.setLayout(layout)
    
    def choose_text_color(self):
        """Open color picker for text color"""
        current_color = QColor(self.settings.get("custom_text_color"))
        color = QColorDialog.getColor(current_color, self, "Choose Text Color")
        if color.isValid():
            self.settings.set("custom_text_color", color.name())
    
    def enable_position_mode(self):
        """Enable position editing mode on overlay"""
        if self.parent_app and self.parent_app.overlay:
            self.parent_app.overlay.enable_edit_mode()
            self.hide()  # Hide settings while positioning
    
    def save_settings(self):
        """Save all settings"""
        self.settings.set("display_mode", self.display_mode.currentIndex())
        self.settings.set("overlay_size", self.size_combo.currentIndex())
        self.settings.set("show_background", self.show_bg_check.isChecked())
        self.settings.set("auto_hide", self.auto_hide_check.isChecked())
        self.accept()
    
    def reset_settings(self):
        """Reset all settings to defaults"""
        self.settings.reset()
        self.display_mode.setCurrentIndex(self.settings.get("display_mode"))
        self.size_combo.setCurrentIndex(self.settings.get("overlay_size"))
        self.show_bg_check.setChecked(self.settings.get("show_background"))
        self.auto_hide_check.setChecked(self.settings.get("auto_hide"))


class BatteryMonitorApp:
    """Main application class"""
    
    def __init__(self):
        self.app = QApplication(sys.argv)
        
        # Set application icon
        app_icon = load_icon()
        self.app.setWindowIcon(app_icon)
        
        self.settings = Settings()
        self.monitor = PS5ControllerMonitor()
        
        # Create system tray icon
        self.create_tray_icon()
        
        # Create overlay window
        self.overlay = OverlayWindow(self.settings)
        self.overlay_visible = True
        self.overlay.show()
        
        # Set up timer to check battery levels
        self.timer = QTimer()
        self.timer.timeout.connect(self.update_battery)
        interval = self.settings.get("update_interval")
        self.timer.start(interval)
        
        # Initial update
        self.update_battery()
    
    def create_tray_icon(self):
        """Create system tray icon with menu"""
        # Load application icon
        icon = load_icon()
        
        self.tray_icon = QSystemTrayIcon(icon, self.app)
        self.tray_icon.setToolTip("PS5 Battery Monitor")
        
        # Create menu
        menu = QMenu()
        
        self.toggle_action = menu.addAction("Hide Overlay")
        self.toggle_action.triggered.connect(self.toggle_overlay)
        
        menu.addSeparator()
        
        settings_action = menu.addAction("Settings...")
        settings_action.triggered.connect(self.open_settings)
        
        refresh_action = menu.addAction("Refresh Now")
        refresh_action.triggered.connect(self.update_battery)
        
        menu.addSeparator()
        
        exit_action = menu.addAction("Exit")
        exit_action.triggered.connect(self.exit_app)
        
        self.tray_icon.setContextMenu(menu)
        self.tray_icon.show()
    
    def open_settings(self):
        """Open settings dialog"""
        dialog = SettingsDialog(self.settings, self, None)
        result = dialog.exec_()
        if result == QDialog.Accepted:
            # Settings were saved, update overlay
            self.overlay.update_style()
            self.overlay.position_window()
            count = self.monitor.find_controllers()
            levels = self.monitor.get_battery_levels()
            self.overlay.update_battery(count, levels)
            # Update timer interval if changed
            interval = self.settings.get("update_interval")
            self.timer.setInterval(interval)
    
    def toggle_overlay(self):
        """Toggle overlay visibility"""
        self.overlay_visible = not self.overlay_visible
        
        if self.overlay_visible:
            self.overlay.show()
            self.toggle_action.setText("Hide Overlay")
        else:
            self.overlay.hide()
            self.toggle_action.setText("Show Overlay")
    
    def update_battery(self):
        """Update battery levels"""
        count = self.monitor.find_controllers()
        levels = self.monitor.get_battery_levels()
        is_wireless = getattr(self.monitor, 'is_wireless', None)
        
        # Update overlay
        self.overlay.update_battery(count, levels, is_wireless)
        
        # Update tray tooltip
        if count == 0:
            self.tray_icon.setToolTip("PS5 Battery Monitor\nNo controllers connected")
        elif count == 1:
            level = levels[0]
            if level >= 0:
                self.tray_icon.setToolTip(f"PS5 Battery Monitor\nBattery: {level}%")
            else:
                self.tray_icon.setToolTip("PS5 Battery Monitor\nBattery: Unknown")
        else:
            tooltip_parts = ["PS5 Battery Monitor"]
            for i, level in enumerate(levels):
                if level >= 0:
                    tooltip_parts.append(f"Controller {i+1}: {level}%")
                else:
                    tooltip_parts.append(f"Controller {i+1}: Unknown")
            self.tray_icon.setToolTip("\n".join(tooltip_parts))
    
    def exit_app(self):
        """Exit the application"""
        self.tray_icon.hide()
        self.app.quit()
    
    def run(self):
        """Run the application"""
        return self.app.exec_()


if __name__ == "__main__":
    # Check if running in WSL
    is_wsl = 'microsoft' in platform.uname().release.lower() or 'wsl' in platform.uname().release.lower()
    
    if is_wsl and not os.environ.get('DISPLAY'):
        print("\n" + "="*60)
        print("ERROR: Running in WSL without display server")
        print("="*60)
        print("\nYou're running this from Windows Subsystem for Linux (WSL).")
        print("This GUI application needs to run on Windows directly.\n")
        print("SOLUTION 1 (Recommended - Run on Windows):")
        print("-" * 60)
        print("1. Install Python for Windows from python.org")
        print("2. Open Windows PowerShell or CMD (not WSL)")
        print("3. Navigate to: C:\\workspace\\Nova pasta")
        print("4. Install dependencies:")
        print("   py -m pip install -r requirements.txt")
        print("5. Run the application:")
        print("   py ps5_battery_monitor.py\n")
        
        print("SOLUTION 2 (Advanced - X11 in WSL):")
        print("-" * 60)
        print("1. Install VcXsrv or X410 on Windows")
        print("2. Set environment variable:")
        print("   export DISPLAY=:0")
        print("3. Then run this script again\n")
        print("="*60)
        sys.exit(1)
    
    # Check for display on Linux
    if platform.system() == 'Linux' and not is_wsl and not os.environ.get('DISPLAY'):
        print("\nERROR: No DISPLAY environment variable set.")
        print("Make sure you're running this in a graphical environment.\n")
        sys.exit(1)
    
    app = BatteryMonitorApp()
    sys.exit(app.run())
