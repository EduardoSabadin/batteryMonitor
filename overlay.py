"""
Overlay window for displaying battery information
"""
import sys
import os
import platform
from PyQt5.QtWidgets import QWidget, QLabel, QVBoxLayout, QApplication
from PyQt5.QtCore import QTimer, Qt
from PyQt5.QtGui import QIcon, QPixmap, QPainter, QColor, QFont
from settings import get_battery_icon


def load_icon():
    """Load the application icon from icon.png"""
    # Handle PyInstaller bundled path
    if getattr(sys, 'frozen', False):
        base_path = sys._MEIPASS
    else:
        base_path = os.path.dirname(os.path.abspath(__file__))
    
    icon_path = os.path.join(base_path, "icon.png")
    
    if os.path.exists(icon_path):
        return QIcon(icon_path)
    else:
        print(f"Warning: icon.png not found at {icon_path}")
        pixmap = QPixmap(64, 64)
        pixmap.fill(QColor(0, 120, 215))
        return QIcon(pixmap)


class OverlayWindow(QWidget):
    """Battery overlay window"""
    
    def __init__(self, settings):
        super().__init__()
        self.settings = settings
        self.controller_count = 0
        self.battery_levels = []
        self.is_wireless = []
        self.battery_text = ""
        
        # Edit mode for repositioning
        self.edit_mode = False
        self.drag_position = None
        
        # Blinking state for low battery
        self.is_blinking = False
        self.blink_visible = True
        self.blink_timer = QTimer()
        self.blink_timer.timeout.connect(self.toggle_blink)
        
        # Timer for blink interval
        self.blink_interval_timer = QTimer()
        self.blink_interval_timer.timeout.connect(self.check_low_battery)
        self.blink_interval_timer.start(120000)  # 2 minutes
        
        self.init_ui()
    
    def init_ui(self):
        """Initialize the overlay window"""
        # Window flags for overlay - maximized for fullscreen compatibility
        self.base_flags = (
            Qt.WindowStaysOnTopHint |
            Qt.FramelessWindowHint |
            Qt.Tool |
            Qt.WindowTransparentForInput |
            Qt.WindowDoesNotAcceptFocus |
            Qt.X11BypassWindowManagerHint
        )
        self.setWindowFlags(self.base_flags)
        
        # Transparency attributes
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.setAttribute(Qt.WA_ShowWithoutActivating)
        self.setAttribute(Qt.WA_TransparentForMouseEvents)
        self.setAttribute(Qt.WA_NoSystemBackground)
        
        # Timer to force window to top (for fullscreen)
        self.top_timer = QTimer()
        self.top_timer.timeout.connect(self.force_to_top)
        self.top_timer.start(100)  # Every 100ms - aggressive for fullscreen
        
        # Layout
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(5)
        
        self.label = QLabel(self)
        self.label.setText("Initializing...")
        layout.addWidget(self.label)
        
        self.update_style()
        self.position_window()
    
    def update_style(self):
        """Update overlay style based on settings"""
        text_color = self.settings.get("custom_text_color")
        show_bg = self.settings.get("show_background")
        
        # Get font size based on overlay_size setting
        size_map = {0: "12pt", 1: "14pt", 2: "18pt"}  # small, medium, large
        font_size = size_map.get(self.settings.get("overlay_size"), "14pt")
        
        # Add yellow border if in edit mode
        border_style = "border: 3px dashed yellow;" if self.edit_mode else ""
        
        if show_bg:
            bg_color = self.settings.get("custom_bg_color")
            self.label.setStyleSheet(f"""
                QLabel {{
                    color: {text_color};
                    background-color: {bg_color};
                    font-size: {font_size};
                    font-weight: bold;
                    padding: 5px 10px;
                    border-radius: 5px;
                    {border_style}
                }}
            """)
        else:
            self.label.setStyleSheet(f"""
                QLabel {{
                    color: {text_color};
                    background-color: transparent;
                    font-size: {font_size};
                    font-weight: bold;
                    padding: 5px 10px;
                    {border_style}
                }}
            """)
        
        self.label.setText(self.battery_text if self.battery_text else "Initializing...")
        self.label.adjustSize()
        self.setFixedSize(self.label.size())
    
    def position_window(self):
        """Position the window based on settings"""
        screen = QApplication.primaryScreen().geometry()
        
        # Check for percentage-based position
        custom_x_pct = self.settings.get("overlay_custom_x_pct")
        custom_y_pct = self.settings.get("overlay_custom_y_pct")
        
        if custom_x_pct is not None and custom_y_pct is not None:
            x = int(screen.width() * custom_x_pct)
            y = int(screen.height() * custom_y_pct)
            self.move(x, y)
        else:
            # Default to top-right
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
        self.is_wireless = is_wireless if is_wireless else []
        
        # Stop blinking if battery is no longer low
        self.check_low_battery()
        
        # Auto-hide when no controller
        if self.settings.get("auto_hide") and controllers_count == 0:
            self.hide()
            return
        
        # Generate text based on display mode
        display_mode = self.settings.get("display_mode")
        
        if controllers_count == 0:
            self.battery_text = "❓" if display_mode == 2 else "🎮 No Controller"
        elif controllers_count == 1:
            level = battery_levels[0]
            if level >= 0:
                icon = get_battery_icon(level)
                # Add thunder icon if plugged (not wireless) - using text-based symbol
                plugged_icon = "" if (self.is_wireless and self.is_wireless[0]) else "🗲"
                
                if display_mode == 0:
                    self.battery_text = f"{plugged_icon}{level}%".strip()
                elif display_mode == 1:
                    self.battery_text = f"{plugged_icon}{icon} {level}%".strip()
                else:
                    self.battery_text = f"{plugged_icon}{icon}".strip()
            else:
                self.battery_text = "❓"
        else:
            # Multiple controllers
            if display_mode == 2:
                # Icon only mode - show icons with thunder if plugged
                icons = []
                for i, level in enumerate(battery_levels):
                    if level >= 0:
                        icon = get_battery_icon(level)
                        plugged = "" if (i < len(self.is_wireless) and self.is_wireless[i]) else "🗲"
                        icons.append(f"{plugged}{icon}".strip())
                    else:
                        icons.append("❓")
                self.battery_text = " ".join(icons)
            else:
                parts = []
                for i, level in enumerate(battery_levels):
                    plugged_icon = "" if (i < len(self.is_wireless) and self.is_wireless[i]) else "🗲"
                    if level >= 0:
                        icon = get_battery_icon(level)
                        if display_mode == 0:
                            parts.append(f"{plugged_icon}P{i+1}: {level}%".strip())
                        else:
                            parts.append(f"{plugged_icon}P{i+1}: {icon} {level}%".strip())
                    else:
                        parts.append(f"P{i+1}: ❓")
                self.battery_text = " | ".join(parts)
        
        self.update_style()
        self.setFixedSize(self.label.size())
        if not self.edit_mode:
            self.position_window()
        
        self.raise_()
        self.show()
        self.force_to_top()
        self.update()
    
    def check_low_battery(self):
        """Check if any wireless controller has low battery"""
        if self.edit_mode:
            return
        
        has_low_battery = False
        for i, level in enumerate(self.battery_levels):
            if level >= 0 and level <= 20 and (i < len(self.is_wireless) and self.is_wireless[i]):
                has_low_battery = True
                break
        
        if has_low_battery and not self.is_blinking:
            self.start_blinking()
        elif not has_low_battery and self.is_blinking:
            self.stop_blinking()
    
    def start_blinking(self):
        """Start blinking animation"""
        self.is_blinking = True
        self.blink_timer.start(500)
    
    def stop_blinking(self):
        """Stop blinking animation"""
        self.is_blinking = False
        self.blink_timer.stop()
        self.blink_visible = True
        if not self.edit_mode:
            self.show()
    
    def toggle_blink(self):
        """Toggle visibility for blink effect"""
        if self.edit_mode:
            return
        self.blink_visible = not self.blink_visible
        if self.blink_visible:
            self.show()
        else:
            self.hide()
    
    def enable_edit_mode(self):
        """Enable position editing mode"""
        print("Entering edit mode")
        self.edit_mode = True
        
        self.top_timer.stop()
        self.setAttribute(Qt.WA_TransparentForMouseEvents, False)
        self.setAttribute(Qt.WA_ShowWithoutActivating, False)
        
        # Normal window for editing
        self.setWindowFlags(Qt.Window | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint)
        
        # Remove Windows extended styles that block input
        if platform.system() == 'Windows':
            try:
                import ctypes
                GWL_EXSTYLE = -20
                hwnd = int(self.winId())
                current_style = ctypes.windll.user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
                WS_EX_TRANSPARENT = 0x00000020
                WS_EX_NOACTIVATE = 0x08000000
                new_style = current_style & ~WS_EX_TRANSPARENT & ~WS_EX_NOACTIVATE
                ctypes.windll.user32.SetWindowLongW(hwnd, GWL_EXSTYLE, new_style)
                print(f"Windows style changed from {current_style:08x} to {new_style:08x}")
            except Exception as e:
                print(f"Failed to change window style: {e}")
        
        # Update style to show yellow border
        self.update_style()
        self.show()
        self.raise_()
        self.activateWindow()
        self.setFocus()
        print("Edit mode enabled")
    
    def mousePressEvent(self, event):
        """Handle mouse press for dragging"""
        print(f"Mouse press: edit_mode={self.edit_mode}, button={event.button()}")
        if self.edit_mode and event.button() == Qt.LeftButton:
            self.drag_position = event.globalPos() - self.frameGeometry().topLeft()
            print(f"Drag started at {self.drag_position}")
            event.accept()
        else:
            event.ignore()
    
    def mouseMoveEvent(self, event):
        """Handle mouse move for dragging"""
        if self.edit_mode and event.buttons() == Qt.LeftButton and self.drag_position:
            new_pos = event.globalPos() - self.drag_position
            self.move(new_pos)
            print(f"Moving to {new_pos}")
            event.accept()
        else:
            event.ignore()
    
    def mouseReleaseEvent(self, event):
        """Handle mouse release - save position and exit edit mode"""
        print(f"Mouse release: edit_mode={self.edit_mode}")
        if self.edit_mode and event.button() == Qt.LeftButton:
            # Save position as percentage
            pos = self.pos()
            screen = QApplication.primaryScreen().geometry()
            
            x_pct = pos.x() / screen.width() if screen.width() > 0 else 0.8
            y_pct = pos.y() / screen.height() if screen.height() > 0 else 0.05
            
            x_pct = max(0.0, min(1.0, x_pct))
            y_pct = max(0.0, min(1.0, y_pct))
            
            print(f"Saving position: {x_pct:.2%}, {y_pct:.2%}")
            self.settings.set("overlay_custom_x_pct", x_pct)
            self.settings.set("overlay_custom_y_pct", y_pct)
            self.settings.save()
            
            # Exit edit mode
            self.edit_mode = False
            self.setWindowFlags(self.base_flags)
            self.setAttribute(Qt.WA_TransparentForMouseEvents, True)
            self.setAttribute(Qt.WA_ShowWithoutActivating, True)
            self.drag_position = None
            
            self.top_timer.start(100)  # Restart with aggressive interval
            self.show()
            
            # Immediately apply force_to_top to restore fullscreen compatibility
            QTimer.singleShot(100, self.force_to_top)
            
            self.update_battery(self.controller_count, self.battery_levels)
            print("Edit mode exited")
            event.accept()
        else:
            event.ignore()
    
    def force_to_top(self):
        """Force window to stay on top, even over exclusive fullscreen"""
        if not self.isVisible() or self.edit_mode:
            return
        
        self.raise_()
        
        if platform.system() == 'Windows':
            try:
                import ctypes
                
                # Constants
                HWND_TOPMOST = -1
                SWP_NOMOVE = 0x0002
                SWP_NOSIZE = 0x0001
                SWP_NOACTIVATE = 0x0010
                SWP_SHOWWINDOW = 0x0040
                SWP_ASYNCWINDOWPOS = 0x4000
                
                GWL_EXSTYLE = -20
                
                # Extended styles for overlay
                WS_EX_TOPMOST = 0x00000008
                WS_EX_LAYERED = 0x00080000
                WS_EX_TRANSPARENT = 0x00000020
                WS_EX_NOACTIVATE = 0x08000000
                WS_EX_TOOLWINDOW = 0x00000080
                
                hwnd = int(self.winId())
                
                # Set extended styles aggressively
                new_exstyle = WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW
                ctypes.windll.user32.SetWindowLongW(hwnd, GWL_EXSTYLE, new_exstyle)
                
                # Force to absolute topmost
                ctypes.windll.user32.SetWindowPos(
                    hwnd, HWND_TOPMOST, 0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS
                )
                
            except Exception as e:
                pass  # Silently ignore errors
        else:
            self.raise_()
