"""
Quick script to generate dualsense_icon.ico using PIL
Run this before building if you want a proper .ico file
"""
import sys

try:
    from PIL import Image
    from PyQt5.QtWidgets import QApplication
    from PyQt5.QtGui import QPixmap, QPainter, QColor, QPainterPath
    from PyQt5.QtCore import Qt
    import os
    
    def create_dualsense_icon(size=64):
        """Create a DualSense controller icon"""
        pixmap = QPixmap(size, size)
        pixmap.fill(QColor(0, 0, 0, 0))
        
        painter = QPainter(pixmap)
        painter.setRenderHint(QPainter.Antialiasing)
        
        s = size / 64.0
        
        body_color = QColor(240, 240, 245)
        painter.setBrush(body_color)
        painter.setPen(QColor(60, 60, 80, 200))
        
        body_path = QPainterPath()
        body_path.addRoundedRect(8*s, 20*s, 48*s, 32*s, 8*s, 8*s)
        painter.drawPath(body_path)
        
        painter.drawEllipse(int(4*s), int(32*s), int(16*s), int(24*s))
        painter.drawEllipse(int(44*s), int(32*s), int(16*s), int(24*s))
        
        dpad_color = QColor(50, 50, 60)
        painter.setBrush(dpad_color)
        painter.setPen(Qt.NoPen)
        painter.drawRect(int(16*s), int(30*s), int(3*s), int(8*s))
        painter.drawRect(int(14*s), int(32*s), int(7*s), int(3*s))
        
        painter.setBrush(QColor(200, 50, 60))
        painter.drawEllipse(int(45*s), int(32*s), int(5*s), int(5*s))
        
        painter.setBrush(QColor(50, 120, 200))
        painter.drawEllipse(int(42*s), int(29*s), int(5*s), int(5*s))
        
        painter.setBrush(QColor(220, 100, 160))
        painter.drawEllipse(int(42*s), int(35*s), int(5*s), int(5*s))
        
        painter.setBrush(QColor(100, 180, 220))
        painter.drawEllipse(int(39*s), int(32*s), int(5*s), int(5*s))
        
        touchpad_color = QColor(30, 30, 40)
        painter.setBrush(touchpad_color)
        painter.drawRoundedRect(int(22*s), int(22*s), int(20*s), int(8*s), int(2*s), int(2*s))
        
        lightbar_color = QColor(0, 120, 215, 180)
        painter.setBrush(lightbar_color)
        painter.drawRoundedRect(int(26*s), int(24*s), int(12*s), int(2*s), int(1*s), int(1*s))
        
        painter.end()
        return pixmap
    
    print("Generating DualSense icon...")
    app = QApplication(sys.argv)
    
    # Create temporary PNG files
    temp_files = []
    sizes = [16, 32, 48, 64, 128, 256]
    
    for size in sizes:
        pixmap = create_dualsense_icon(size)
        temp_file = f"temp_icon_{size}.png"
        pixmap.save(temp_file)
        temp_files.append(temp_file)
    
    # Convert to ICO using PIL
    print("Converting to .ico format...")
    images = [Image.open(f) for f in temp_files]
    images[0].save("dualsense_icon.ico", format="ICO", 
                   sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    
    # Clean up temp files
    for temp_file in temp_files:
        os.remove(temp_file)
    
    # Also save a large PNG for reference
    large_pixmap = create_dualsense_icon(256)
    large_pixmap.save("dualsense_icon.png")
    
    print("✓ dualsense_icon.ico created successfully!")
    print("✓ dualsense_icon.png created successfully!")
    
except ImportError as e:
    print(f"Error: Missing required package")
    print(f"Please install: pip install pillow PyQt5")
    sys.exit(1)
except Exception as e:
    print(f"Error creating icon: {e}")
    sys.exit(1)
