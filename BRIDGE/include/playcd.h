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
 * PLAYCD.H - Stub header for portable builds without CD-ROM support       *
 *                                                                         *
 * The original GetCDClass enumerated physical CD-ROM drives. In portable  *
 * builds, game data is loaded from the filesystem, so this is a no-op.    *
 ***************************************************************************/

#ifndef PLAYCD_H
#define PLAYCD_H

#define MAX_CD_DRIVES 26
#define NO_CD_DRIVE -1

class GetCDClass {
protected:
    int CDDrives[MAX_CD_DRIVES];
    int CDCount;
    int CDIndex;

public:
    GetCDClass(void) : CDCount(0), CDIndex(0) {}
    ~GetCDClass(void) {}

    int Get_First_CD_Drive(void) { return -1; }
    int Get_Next_CD_Drive(void) { return -1; }
    int Get_Number_Of_Drives(void) { return 0; }
};

#endif // PLAYCD_H
