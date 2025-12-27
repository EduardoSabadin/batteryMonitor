"""
Settings and Configuration for PS5 Battery Monitor
"""
import json
import os
from pathlib import Path


class Settings:
    """Manage application settings"""
    
    DEFAULT_SETTINGS = {
        # Overlay Position (0=top-right, 1=top-left, 2=bottom-right, 3=bottom-left)
        "overlay_position": 0,
        
        # Overlay Size (small=0, medium=1, large=2)
        "overlay_size": 1,
        
        # Display Mode (0=percentage, 1=icon+percentage, 2=icon only)
        "display_mode": 0,
        
        # Auto-hide when no controller
        "auto_hide": True,
        
        # Show background
        "show_background": True,
        
        # Match controller color (if False, uses custom color)
        "match_controller_color": False,
        
        # Custom text color (RGB hex)
        "custom_text_color": "#00FF00",
        
        # Custom background color (RGBA hex)
        "custom_bg_color": "#000000C8",
        
        # Margin from screen edge (pixels)
        "margin": 20,
        
        # Update interval (milliseconds)
        "update_interval": 2000
    }
    
    def __init__(self):
        self.settings_file = Path.home() / "ps5_battery_settings.json"
        self.settings = self.DEFAULT_SETTINGS.copy()
        self.load()
    
    def load(self):
        """Load settings from file"""
        if self.settings_file.exists():
            try:
                with open(self.settings_file, 'r') as f:
                    loaded = json.load(f)
                    self.settings.update(loaded)
            except Exception as e:
                print(f"Error loading settings: {e}")
    
    def save(self):
        """Save settings to file"""
        try:
            with open(self.settings_file, 'w') as f:
                json.dump(self.settings, f, indent=4)
        except Exception as e:
            print(f"Error saving settings: {e}")
    
    def get(self, key):
        """Get a setting value"""
        return self.settings.get(key, self.DEFAULT_SETTINGS.get(key))
    
    def set(self, key, value):
        """Set a setting value"""
        self.settings[key] = value
        self.save()
    
    def reset(self):
        """Reset to default settings"""
        self.settings = self.DEFAULT_SETTINGS.copy()
        self.save()


# Controller colors (PS5 DualSense default colors)
CONTROLLER_COLORS = {
    0: "#FFFFFF",  # Player 1 - White/Blue
    1: "#FF0000",  # Player 2 - Red
    2: "#00FF00",  # Player 3 - Green
    3: "#FF00FF",  # Player 4 - Pink
}

# Battery icons (Unicode)
BATTERY_ICONS = {
    "full": "🔋",
    "high": "🔋",
    "medium": "🔋",
    "low": "🪫",
    "critical": "🪫",
    "unknown": "❓"
}

def get_battery_icon(percentage):
    """Get battery icon based on percentage"""
    if percentage < 0:
        return BATTERY_ICONS["unknown"]
    elif percentage <= 10:
        return BATTERY_ICONS["critical"]
    elif percentage <= 30:
        return BATTERY_ICONS["low"]
    elif percentage <= 60:
        return BATTERY_ICONS["medium"]
    elif percentage <= 90:
        return BATTERY_ICONS["high"]
    else:
        return BATTERY_ICONS["full"]
