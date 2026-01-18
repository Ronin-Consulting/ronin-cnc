/*
**	Command & Conquer Red Alert(tm)
**	Copyright 2025 Electronic Arts Inc.
**
**	This program is free software: you can redistribute it and/or modify
**	it under the terms of the GNU General Public License as published by
**	the Free Software Foundation, either version 3 of the License, or
**	(at your option) any later version.
**
**	This program is distributed in the hope that it will be useful,
**	but WITHOUT ANY WARRANTY; without even the implied warranty of
**	MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
**	GNU General Public License for more details.
**
**	You should have received a copy of the GNU General Public License
**	along with this program.  If not, see <http://www.gnu.org/licenses/>.
*/

/***************************************************************************
 * WINCOMM.H - Stub header for portable builds without modem support       *
 *                                                                         *
 * The original WinModemClass handled serial port/modem communications.    *
 * In portable builds, modem multiplayer is not supported, so this is a    *
 * stub that compiles but does nothing.                                    *
 ***************************************************************************/

#ifndef WINCOMM_H
#define WINCOMM_H

#include <stddef.h>

#ifndef HANDLE
typedef void* HANDLE;
#endif

// Modem status flags (stubs)
#define CD_SET     0x80
#define CTS_SET    0x10
#define DSR_SET    0x20
#define RI_SET     0x40

// Serial port status codes (stubs)
#define ASSUCCESS    0
#define ASUSERABORT  1

enum WinCommDialMethodType {
    WC_TOUCH_TONE = 0,
    WC_PULSE
};

class WinModemClass {
public:
    WinModemClass(void) : PortHandle(NULL) {}
    ~WinModemClass(void) {}

    HANDLE Serial_Port_Open(char*, int, int, int, int, int) { return NULL; }
    void Serial_Port_Close(void) {}
    int Read_From_Serial_Port(unsigned char*, int) { return 0; }
    void Write_To_Serial_Port(unsigned char*, int) {}
    void Set_Modem_Dial_Type(WinCommDialMethodType) {}
    unsigned Get_Modem_Status(void) { return 0; }
    void Set_Serial_DTR(bool) {}
    int Get_Modem_Result(int, char*, int) { return 0; }
    void Dial_Modem(char*) {}
    int Send_Command_To_Modem(char*, char, char*, int, int, int) { return 0; }
    void Set_Echo_Function(void(*)(char)) {}
    void Set_Abort_Function(int(*)(void)) {}
    HANDLE Get_Port_Handle(void) { return PortHandle; }

private:
    HANDLE PortHandle;
};

extern WinModemClass *SerialPort;

#endif // WINCOMM_H
