"""
Controller Battery Monitor
Displays battery levels of connected game controllers in system tray and overlay
Supports PS5 DualSense and PS4 DualShock 4 controllers
"""
import sys
from PyQt5.QtWidgets import (QApplication, QSystemTrayIcon, QMenu, QDialog, QLabel,
                              QVBoxLayout, QHBoxLayout, QComboBox, QCheckBox, 
                              QPushButton, QGroupBox, QColorDialog)
from PyQt5.QtCore import QTimer, Qt
from PyQt5.QtGui import QColor
from controllers import ControllerMonitor
from overlay import OverlayWindow, load_icon
from settings import Settings


class SettingsDialog(QDialog):
    """Settings dialog for customization"""
    
    def __init__(self, settings, parent_app=None, parent=None):
        super().__init__(parent)
        self.settings = settings
        self.parent_app = parent_app
        self.setWindowTitle("Battery Monitor - Settings")
        self.setModal(False)
        self.setMinimumWidth(400)
        # Prevent app from closing when dialog closes
        self.setWindowFlag(Qt.WindowCloseButtonHint, True)
        self.setAttribute(Qt.WA_QuitOnClose, False)
        
        self.init_ui()
    
    def init_ui(self):
        """Initialize settings UI"""
        layout = QVBoxLayout(self)
        
        # Display settings
        display_group = QGroupBox("Display Settings")
        display_layout = QVBoxLayout()
        
        # Display mode
        mode_layout = QHBoxLayout()
        mode_layout.addWidget(QLabel("Display Mode:"))
        self.display_mode = QComboBox()
        self.display_mode.addItems(["Percentage Only", "Icon + Percentage", "Icon Only"])
        self.display_mode.setCurrentIndex(self.settings.get("display_mode"))
        mode_layout.addWidget(self.display_mode)
        display_layout.addLayout(mode_layout)
        
        # Text size
        size_layout = QHBoxLayout()
        size_layout.addWidget(QLabel("Text Size:"))
        self.text_size = QComboBox()
        self.text_size.addItems(["Small", "Medium", "Large"])
        self.text_size.setCurrentIndex(self.settings.get("overlay_size"))
        size_layout.addWidget(self.text_size)
        display_layout.addLayout(size_layout)
        
        # Background
        self.show_bg_check = QCheckBox("Show Background")
        self.show_bg_check.setChecked(self.settings.get("show_background"))
        display_layout.addWidget(self.show_bg_check)
        
        # Auto-hide
        self.auto_hide_check = QCheckBox("Auto-hide when no controller")
        self.auto_hide_check.setChecked(self.settings.get("auto_hide"))
        display_layout.addWidget(self.auto_hide_check)
        
        display_group.setLayout(display_layout)
        layout.addWidget(display_group)
        
        # Color settings
        color_group = QGroupBox("Color Settings")
        color_layout = QVBoxLayout()
        
        # Text color
        text_color_layout = QHBoxLayout()
        text_color_layout.addWidget(QLabel("Text Color:"))
        self.text_color_btn = QPushButton("Choose Color")
        self.text_color_btn.clicked.connect(self.choose_text_color)
        text_color_layout.addWidget(self.text_color_btn)
        color_layout.addLayout(text_color_layout)
        
        color_group.setLayout(color_layout)
        layout.addWidget(color_group)
        
        # Position settings
        position_group = QGroupBox("Position")
        position_layout = QVBoxLayout()
        
        self.position_btn = QPushButton("Customize Position (Click & Drag)")
        self.position_btn.clicked.connect(self.customize_position)
        position_layout.addWidget(self.position_btn)
        
        position_group.setLayout(position_layout)
        layout.addWidget(position_group)
        
        # Buttons
        button_layout = QHBoxLayout()
        
        reset_btn = QPushButton("Reset to Defaults")
        reset_btn.clicked.connect(self.reset_settings)
        button_layout.addWidget(reset_btn)
        
        button_layout.addStretch()
        
        save_btn = QPushButton("Save")
        save_btn.clicked.connect(self.save_settings)
        button_layout.addWidget(save_btn)
        
        cancel_btn = QPushButton("Cancel")
        cancel_btn.clicked.connect(self.reject)
        button_layout.addWidget(cancel_btn)
        
        layout.addLayout(button_layout)
    
    def choose_text_color(self):
        """Choose text color"""
        current = QColor(self.settings.get("custom_text_color"))
        color = QColorDialog.getColor(current, self, "Choose Text Color")
        if color.isValid():
            self.settings.set("custom_text_color", color.name())
            if self.parent_app:
                self.parent_app.overlay.update_style()
    
    def customize_position(self):
        """Enable overlay position customization"""
        self.close()
        if self.parent_app:
            self.parent_app.overlay.enable_edit_mode()
    
    def save_settings(self):
        """Save settings"""
        self.settings.set("display_mode", self.display_mode.currentIndex())
        self.settings.set("overlay_size", self.text_size.currentIndex())
        self.settings.set("show_background", self.show_bg_check.isChecked())
        self.settings.set("auto_hide", self.auto_hide_check.isChecked())
        self.settings.save()
        
        if self.parent_app:
            self.parent_app.overlay.update_battery(
                self.parent_app.overlay.controller_count,
                self.parent_app.overlay.battery_levels
            )
        
        self.accept()
    
    def reset_settings(self):
        """Reset to default settings"""
        self.settings.reset()
        self.display_mode.setCurrentIndex(self.settings.get("display_mode"))
        self.text_size.setCurrentIndex(self.settings.get("overlay_size"))
        self.show_bg_check.setChecked(self.settings.get("show_background"))
        self.auto_hide_check.setChecked(self.settings.get("auto_hide"))
        
        if self.parent_app:
            self.parent_app.overlay.position_window()
            self.parent_app.overlay.update_battery(
                self.parent_app.overlay.controller_count,
                self.parent_app.overlay.battery_levels
            )


class BatteryMonitorApp:
    """Main application class"""
    
    def __init__(self):
        self.app = QApplication(sys.argv)
        self.app.setWindowIcon(load_icon())
        
        self.settings = Settings()
        self.monitor = ControllerMonitor()
        
        self.create_tray_icon()
        
        self.overlay = OverlayWindow(self.settings)
        self.overlay_visible = True
        self.overlay.show()
        
        # Battery update timer
        self.timer = QTimer()
        self.timer.timeout.connect(self.update_battery)
        interval = self.settings.get("update_interval")
        self.timer.start(interval)
        
        self.update_battery()
    
    def create_tray_icon(self):
        """Create system tray icon with menu"""
        icon = load_icon()
        
        self.tray_icon = QSystemTrayIcon(icon, self.app)
        self.tray_icon.setToolTip("Battery Monitor")
        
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
    
    def update_battery(self):
        """Update battery levels"""
        controllers_count = self.monitor.find_controllers()
        battery_levels, is_wireless = self.monitor.get_battery_levels()
        
        if self.overlay_visible:
            self.overlay.update_battery(controllers_count, battery_levels, is_wireless)
    
    def toggle_overlay(self):
        """Toggle overlay visibility"""
        self.overlay_visible = not self.overlay_visible
        
        if self.overlay_visible:
            self.overlay.show()
            self.toggle_action.setText("Hide Overlay")
        else:
            self.overlay.hide()
            self.toggle_action.setText("Show Overlay")
    
    def open_settings(self):
        """Open settings dialog"""
        dialog = SettingsDialog(self.settings, self)
        dialog.exec_()
    
    def exit_app(self):
        """Exit application"""
        self.app.quit()
    
    def run(self):
        """Run application"""
        return self.app.exec_()


def main():
    """Main entry point"""
    app = BatteryMonitorApp()
    sys.exit(app.run())


if __name__ == "__main__":
    main()
