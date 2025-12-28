"""
Controller detection and battery reading
Supports PS5 DualSense and can be extended for other controllers
"""
import hid
from abc import ABC, abstractmethod


class ControllerBase(ABC):
    """Base class for controller implementations"""
    
    @abstractmethod
    def matches(self, device_info):
        """Check if device matches this controller type"""
        pass
    
    @abstractmethod
    def read_battery(self, device_info):
        """Read battery level from controller"""
        pass
    
    @property
    @abstractmethod
    def name(self):
        """Controller name"""
        pass


class DualSenseController(ControllerBase):
    """PS5 DualSense Controller"""
    
    VENDOR_ID = 0x054C
    PRODUCT_ID = 0x0CE6
    
    @property
    def name(self):
        return "PS5 DualSense"
    
    def matches(self, device_info):
        """Check if device is a DualSense controller"""
        return (device_info['vendor_id'] == self.VENDOR_ID and 
                device_info['product_id'] == self.PRODUCT_ID)
    
    def read_battery(self, device_info):
        """Read battery level from DualSense controller
        
        Returns:
            tuple: (battery_percent, is_wireless) or (None, None) on error
        """
        battery_percent = None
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
                        
            except Exception:
                pass
            finally:
                device.close()
                
        except Exception:
            pass
        
        return (battery_percent, wireless)


class DualShock4Controller(ControllerBase):
    """PS4 DualShock 4 Controller"""
    
    VENDOR_ID = 0x054C
    PRODUCT_ID_V1 = 0x05C4  # Original DualShock 4
    PRODUCT_ID_V2 = 0x09CC  # DualShock 4 v2
    
    @property
    def name(self):
        return "PS4 DualShock 4"
    
    def matches(self, device_info):
        """Check if device is a DualShock 4 controller"""
        return (device_info['vendor_id'] == self.VENDOR_ID and 
                device_info['product_id'] in [self.PRODUCT_ID_V1, self.PRODUCT_ID_V2])
    
    def read_battery(self, device_info):
        """Read battery level from DualShock 4 controller
        
        Returns:
            tuple: (battery_percent, is_wireless) or (None, None) on error
        """
        battery_percent = None
        wireless = False
        
        try:
            device = hid.device()
            device.open_path(device_info['path'])
            
            try:
                data = device.read(64, timeout_ms=100)
                if data and len(data) >= 12:
                    report_id = data[0]
                    
                    # DualShock 4 report structure:
                    # USB: Report 0x01, battery at byte 12 (0-10 scale) + charging status
                    # BT: Report 0x11, battery at byte 12
                    
                    if report_id == 0x11:
                        # Bluetooth mode
                        battery_raw = data[12]
                        wireless = True
                        # Scale from 0-8 to 0-100
                        if 0 <= battery_raw <= 8:
                            battery_percent = int((battery_raw / 8.0) * 100)
                    elif report_id == 0x01:
                        # USB mode
                        battery_raw = data[12]
                        wireless = False
                        # Scale from 0-10 to 0-100
                        if 0 <= battery_raw <= 10:
                            battery_percent = battery_raw * 10
                        
            except Exception:
                pass
            finally:
                device.close()
                
        except Exception:
            pass
        
        return (battery_percent, wireless)


class ControllerMonitor:
    """Monitor connected game controllers"""
    
    def __init__(self):
        self.devices = []
        self.battery_levels = []
        self.is_wireless = []
        
        # Register supported controllers
        self.supported_controllers = [
            DualSenseController(),
            DualShock4Controller(),
        ]
    
    def find_controllers(self):
        """Find all connected controllers
        
        Returns:
            int: Number of controllers found
        """
        self.devices = []
        
        try:
            all_devices = hid.enumerate()
            
            # Filter devices that match supported controllers
            for device_info in all_devices:
                for controller_type in self.supported_controllers:
                    if controller_type.matches(device_info):
                        # Deduplicate using path prefix
                        path = device_info['path'].decode('utf-8') if isinstance(device_info['path'], bytes) else str(device_info['path'])
                        base_path = path.split('#')[0] if '#' in path else path.split('&')[0] if '&' in path else path
                        
                        interface = device_info['interface_number']
                        
                        # Only use interface 3, -1, or 0
                        if interface not in [0, 3, -1]:
                            continue
                        
                        # Check if we already have this controller
                        already_added = False
                        for existing_device, existing_controller in self.devices:
                            existing_path = existing_device['path'].decode('utf-8') if isinstance(existing_device['path'], bytes) else str(existing_device['path'])
                            existing_base = existing_path.split('#')[0] if '#' in existing_path else existing_path.split('&')[0] if '&' in existing_path else existing_path
                            
                            if existing_base == base_path:
                                # If new one is interface 3, prefer it
                                if interface == 3:
                                    self.devices.remove((existing_device, existing_controller))
                                    self.devices.append((device_info, controller_type))
                                already_added = True
                                break
                        
                        if not already_added:
                            self.devices.append((device_info, controller_type))
                        break
            
        except Exception as e:
            print(f"Error finding controllers: {e}")
        
        return len(self.devices)
    
    def get_battery_levels(self):
        """Get battery levels from all connected controllers
        
        Returns:
            tuple: (battery_levels, is_wireless) - lists of battery percentages and wireless status
        """
        self.battery_levels = []
        self.is_wireless = []
        
        for device_info, controller_type in self.devices:
            battery_percent, wireless = controller_type.read_battery(device_info)
            
            if battery_percent is not None:
                self.battery_levels.append(battery_percent)
                self.is_wireless.append(wireless)
            else:
                self.battery_levels.append(-1)
                self.is_wireless.append(False)
        
        return (self.battery_levels, self.is_wireless)
