"""
Create DualSense icon file for the application
"""
from PyQt5.QtWidgets import QApplication
from PyQt5.QtGui import QIcon, QPixmap, QPainter, QColor, QPainterPath
from PyQt5.QtCore import Qt
import sys


def create_dualsense_icon(size=64):
    """Create a DualSense controller icon"""
    pixmap = QPixmap(size, size)
    pixmap.fill(QColor(0, 0, 0, 0))  # Transparent background
    
    painter = QPainter(pixmap)
    painter.setRenderHint(QPainter.Antialiasing)
    
    # Scale factor for responsive sizing
    s = size / 64.0
    
    # Controller body (white/light gray)
    body_color = QColor(240, 240, 245)
    painter.setBrush(body_color)
    painter.setPen(QColor(60, 60, 80, 200))
    
    # Main body shape (rounded rectangle)
    body_path = QPainterPath()
    body_path.addRoundedRect(8*s, 20*s, 48*s, 32*s, 8*s, 8*s)
    painter.drawPath(body_path)
    
    # Grips (handles on sides)
    painter.drawEllipse(int(4*s), int(32*s), int(16*s), int(24*s))
    painter.drawEllipse(int(44*s), int(32*s), int(16*s), int(24*s))
    
    # D-pad (left side)
    dpad_color = QColor(50, 50, 60)
    painter.setBrush(dpad_color)
    painter.setPen(Qt.NoPen)
    painter.drawRect(int(16*s), int(30*s), int(3*s), int(8*s))  # Vertical
    painter.drawRect(int(14*s), int(32*s), int(7*s), int(3*s))  # Horizontal
    
    # Action buttons (right side - circle, cross, square, triangle)
    button_color = QColor(200, 50, 60)  # Red for buttons
    painter.setBrush(button_color)
    painter.drawEllipse(int(45*s), int(32*s), int(5*s), int(5*s))  # Circle
    
    button_color2 = QColor(50, 120, 200)  # Blue
    painter.setBrush(button_color2)
    painter.drawEllipse(int(42*s), int(29*s), int(5*s), int(5*s))  # Triangle
    
    button_color3 = QColor(220, 100, 160)  # Pink
    painter.setBrush(button_color3)
    painter.drawEllipse(int(42*s), int(35*s), int(5*s), int(5*s))  # Cross
    
    button_color4 = QColor(100, 180, 220)  # Light blue
    painter.setBrush(button_color4)
    painter.drawEllipse(int(39*s), int(32*s), int(5*s), int(5*s))  # Square
    
    # Touchpad (center top)
    touchpad_color = QColor(30, 30, 40)
    painter.setBrush(touchpad_color)
    painter.drawRoundedRect(int(22*s), int(22*s), int(20*s), int(8*s), int(2*s), int(2*s))
    
    # PlayStation logo area (light bar)
    lightbar_color = QColor(0, 120, 215, 180)  # PS Blue
    painter.setBrush(lightbar_color)
    painter.drawRoundedRect(int(26*s), int(24*s), int(12*s), int(2*s), int(1*s), int(1*s))
    
    painter.end()
    return pixmap


def main():
    """Generate icon files in multiple sizes"""
    app = QApplication(sys.argv)
    
    print("Creating DualSense icon...")
    
    # Create icon in multiple sizes for Windows .ico file
    sizes = [16, 32, 48, 64, 128, 256]
    pixmaps = []
    
    for size in sizes:
        pixmap = create_dualsense_icon(size)
        pixmaps.append(pixmap)
        # Save individual PNG files
        pixmap.save(f"icon_{size}.png")
        print(f"✓ Created icon_{size}.png")
    
    # Create the main icon file
    # Note: QIcon doesn't directly save to .ico, so we save the largest PNG
    # For a proper .ico file, you would need to use PIL or a converter tool
    largest_pixmap = create_dualsense_icon(256)
    largest_pixmap.save("dualsense_icon.png")
    print("✓ Created dualsense_icon.png (256x256)")
    
    print("\n" + "="*60)
    print("Icon files created successfully!")
    print("="*60)
    print("\nTo create a proper .ico file for Windows:")
    print("1. Use an online converter (e.g., convertio.co/png-ico/)")
    print("2. Upload dualsense_icon.png")
    print("3. Download as dualsense_icon.ico")
    print("4. Place it in the project folder")
    print("\nOr install PIL and uncomment the PIL code in build_exe.py")
    print("="*60 + "\n")


if __name__ == "__main__":
    main()
