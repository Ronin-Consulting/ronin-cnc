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

/* $Header: /counterstrike/STARTUP.CPP 6     3/15/97 7:18p Steve_tall $ */
/***********************************************************************************************
 ***              C O N F I D E N T I A L  ---  W E S T W O O D  S T U D I O S               ***
 ***********************************************************************************************
 *                                                                                             *
 *                 Project Name : Command & Conquer                                            *
 *                                                                                             *
 *                    File Name : STARTUP.CPP                                                  *
 *                                                                                             *
 *                   Programmer : Joe L. Bostic                                                *
 *                                                                                             *
 *                   Start Date : October 3, 1994                                              *
 *                                                                                             *
 *                  Last Update : September 30, 1996 [JLB]                                     *
 *                                                                                             *
 *---------------------------------------------------------------------------------------------*
 * Functions:                                                                                  *
 *   Prog_End -- Cleans up library systems in prep for game exit.                              *
 *   main -- Initial startup routine (preps library systems).                                  *
 * - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - */

#include	"function.h"
#ifdef WIN32
#ifndef PORTABLE
#include 	<windows.h>
#endif
#else
#include	<conio.h>
#include	<io.h>
#endif

#ifdef _WIN32
#include <direct.h> //chdir
#else
#include <unistd.h>
#endif

// Phase 2: FFI for Rust bundle path resolution (macOS .app bundles)
#ifdef PORTABLE
extern "C" int rust_get_resource_path(char* buffer, size_t buffer_len);
// Platform quit function (defined in compatstubs.cpp)
void Platform_Send_Quit();
#endif

#ifdef _WIN32
#include  "ccdde.h"
#include	"ipx95.h"
#endif	//WIN32

#ifdef MCIMPEG // Denzil 6/15/98
#include "mcimovie.h"
#endif

#ifdef WOLAPI_INTEGRATION
//#include "WolDebug.h"
#endif

bool Read_Private_Config_Struct(FileClass & file, NewConfigType * config);
void Print_Error_End_Exit(char * string);
void Print_Error_Exit(char * string);

#ifdef WIN32
//WinTimerClass * WinTimer;
extern void Create_Main_Window ( HANDLE instance , int command_show , int width , int height);
extern bool RA95AlreadyRunning;
#ifdef _WIN32
HINSTANCE	ProgramInstance;
#endif
void Check_Use_Compressed_Shapes (void);
void Read_Setup_Options(RawFileClass *config_file);
bool VideoBackBufferAllowed = true;
#else
BOOL Init_Timer_System(unsigned int freq, int partial = FALSE);
BOOL Remove_Timer_System(VOID);
#endif	//WIN32

const char* Game_Registry_Key();

#if (ENGLISH)
#define WINDOW_NAME		"Red Alert"
#endif

#if (FRENCH)
#define WINDOW_NAME		"Alerte Rouge"
#endif

#if (GERMAN)
#define WINDOW_NAME		"Alarmstufe Rot"
#endif



/***********************************************************************************************
 * main -- Initial startup routine (preps library systems).                                    *
 *                                                                                             *
 *    This is the routine that is first called when the program starts up. It basically        *
 *    handles the command line parsing and setting up library systems.                         *
 *                                                                                             *
 * INPUT:   argc  -- Number of command line arguments.                                         *
 *                                                                                             *
 *          argv  -- Pointer to array of command line argument strings.                        *
 *                                                                                             *
 * OUTPUT:  Returns with execution failure code (if any).                                      *
 *                                                                                             *
 * WARNINGS:   none                                                                            *
 *                                                                                             *
 * HISTORY:                                                                                    *
 *   03/20/1995 JLB : Created.                                                                 *
 *=============================================================================================*/
#ifdef _WIN32
//int PASCAL WinMain(HINSTANCE, HINSTANCE, char *, int )
int PASCAL WinMain ( HINSTANCE instance , HINSTANCE , char * command_line , int command_show )
#else	//WIN32
// When building as a library for Rust, export as ra_game_main
#ifdef BUILDING_LIBRARY
extern "C" int ra_game_main(int argc, char * argv[])
#else
int main(int argc, char * argv[])
#endif
#endif	//WIN32

{
#if defined(WIN32) && !defined(PORTABLE)

	#ifndef MPEGMOVIE // Denzil 6/10/98
	DDSCAPS	surface_capabilities;
	#endif

	/*
	** First thing to do is check if there is another instance of Red Alert already running
	**  and if so, switch to the existing instance and terminate ourselves.
	*/
	SpawnedFromWChat = false;

	if (RA95AlreadyRunning) {	//Set in the DDEServer constructor
		//MessageBox (NULL, "Error - attempt to restart Red Alert 95 when already running.", "Red Alert", MB_ICONEXCLAMATION|MB_OK);

		HWND ccwindow;
    	ccwindow = FindWindow (WINDOW_NAME, WINDOW_NAME);
    	if (ccwindow) {
    		SetForegroundWindow ( ccwindow );
    		ShowWindow ( ccwindow, SW_RESTORE );
    	}

		return (EXIT_SUCCESS);
	}


#endif
//printf("in program.\n");getch();
//printf("ram free = %ld\n",Ram_Free(MEM_NORMAL));getch();
#ifdef WIN32
	if (Ram_Free(MEM_NORMAL) < 7000000) {
#else

	void *temp_mem = malloc (13*1024*1024);
	if (temp_mem) {
		free (temp_mem);
	}else{

	//if (Ram_Free(MEM_NORMAL) < 13000000) {
//	if (Ram_Free(MEM_NORMAL) < 3500000) {
#endif
		printf (TEXT_NO_RAM);

#ifndef WIN32
		printf (TEXT_USE_START_MENU);
		getch();
#endif

#if (0)

		/*
		** Take a stab at finding out how much memory there is available.
		*/

		for ( int mem = 13*1024*1024 ; mem >0 ; mem -=1024 ) {
			temp_mem = malloc (mem);
			if (temp_mem){
				free (temp_mem);
				printf ("Memory available: %d", mem);
				break;
			}
		}

		getch();
#endif	//(0)
		return(EXIT_FAILURE);
	}

#ifdef _WIN32

	if (strstr(command_line, "f:\\projects\\c&c0") != NULL ||
			strstr(command_line, "F:\\PROJECTS\\C&C0") != NULL) {
		MessageBox(0, "Playing off of the network is not allowed.", "Red Alert", MB_OK|MB_ICONSTOP);
		return(EXIT_FAILURE);
	}

	int		argc;				//Command line argument count
	unsigned	command_scan;
	char		command_char;
	char *	argv[20];		//Pointers to command line arguments
	char		path_to_exe[132];

	ProgramInstance = instance;

	/*
	** Get the full path to the .EXE
	*/
	GetModuleFileName (instance, &path_to_exe[0], 132);

	/*
	** First argument is supposed to be a pointer to the .EXE that is running
	**
	*/
	argc=1;							//Set argument count to 1
	argv[0]=&path_to_exe[0];	//Set 1st command line argument to point to full path

	/*
	** Get pointers to command line arguments just like if we were in DOS
	**
	** The command line we get is cr/zero? terminated.
	**
	*/

	command_scan=0;

	do {
		/*
		** Scan for non-space character on command line
		*/
		do {
			command_char = *( command_line+command_scan++ );
		} while ( command_char==' ' );

		if ( command_char!=0 && command_char != 13 ) {
			argv[argc++]=command_line+command_scan-1;

			/*
			** Scan for space character on command line
			*/
			do {
				command_char = *( command_line+command_scan++ );
			} while ( command_char!=' ' && command_char != 0 && command_char!=13 );
		*( command_line+command_scan-1 ) = 0;
		}

	} while ( command_char != 0 && command_char != 13 && argc<20 );

#endif	//WIN32

	/*
	**	Change directory to the where the executable is located. Handle the
	**	case where there is no path attached to argv[0].
	**  For PORTABLE builds, the user is expected to run from the game data directory,
	**  so we skip this chdir to avoid breaking file access.
	*/
#ifndef PORTABLE
	char drive[_MAX_DRIVE];
	char path[_MAX_PATH];
	unsigned drivecount;
	_splitpath(argv[0], drive, path, NULL, NULL);

	if (!drive[0]) {
		unsigned olddrive;
		_dos_getdrive(&olddrive);
		drive[0] = ('A' + olddrive)-1;
	}
	_dos_setdrive(toupper((drive[0])-'A')+1, &drivecount);

	if (!path[0]) {
		strcpy(path, ".");
	}

	if (path[strlen(path)-1] == '\\') {
		path[strlen(path)-1] = '\0';
	}
	chdir(path);
#else
	/*
	** Phase 2: For PORTABLE builds (macOS .app bundles), Rust normally sets the working
	** directory via init_resource_path() before calling ra_game_main(). This is a fallback
	** in case that didn't happen (e.g., direct invocation for testing).
	*/
	{
		char resource_path[1024];
		if (rust_get_resource_path(resource_path, sizeof(resource_path)) > 0) {
			// Only change directory if we got a valid path different from current
			if (strcmp(resource_path, ".") != 0) {
				if (chdir(resource_path) == 0) {
					printf("Changed to resource path: %s\n", resource_path);
				}
			}
		}
	}
#endif

#ifdef WOLAPI_INTEGRATION
	//	Look for special wolapi install program, used after the patch to version 3, to install "Shared Internet Components".
	WIN32_FIND_DATA wfd;
	HANDLE hWOLSetupFile = FindFirstFile( "wolsetup.exe", &wfd );
	bool bWOLSetupFile = ( hWOLSetupFile != INVALID_HANDLE_VALUE );
//	if( bWOLSetupFile )
//		debugprint( "Found wolsetup.exe\n" );
	FindClose( hWOLSetupFile );
	//	Look for special registry entry that tells us when the setup exe has done its thing.
	HKEY hKey;
	RegOpenKeyEx( HKEY_LOCAL_MACHINE, Game_Registry_Key(), 0, KEY_READ, &hKey );
	DWORD dwValue;
	DWORD dwBufSize = sizeof( DWORD );
	if( RegQueryValueEx( hKey, "WolapiInstallComplete", 0, NULL, (LPBYTE)&dwValue, &dwBufSize ) == ERROR_SUCCESS )
	{
//		debugprint( "Found WolapiInstallComplete in registry\n" );
		//	Setup has finished. Delete the setup exe and remove reg key.
		if( bWOLSetupFile )
		{
			if( DeleteFile( "wolsetup.exe" ) )
				RegDeleteValue( hKey, "WolapiInstallComplete" );
		}
		else
			RegDeleteValue( hKey, "WolapiInstallComplete" );
	}
	RegCloseKey( hKey );

	//	I've been having problems getting the patch to delete "conquer.eng", which is present in the game
	//	directory for 1.08, but which must NOT be present for this version (Aftermath mix files provide the
	//	string overrides that the 1.08 separate conquer.eng did before Aftermath).
	//	Delete conquer.eng if it's found.
	if( FindFirstFile( "conquer.eng", &wfd ) != INVALID_HANDLE_VALUE )
		DeleteFile( "conquer.eng" );

#endif

	if (Parse_Command_Line(argc, argv)) {

#if(TEN)
	//
	// Only allow the TEN version of the game to run if the TEN
	// or AllowSoloPlayOptions arguments are specified.
	//
	if (Session.AllowSolo==0 && Session.Type != GAME_TEN) {
#ifdef WIN32
		MessageBox(NULL, "Red Alert for TEN\n (c) 1996 Westwood Studios",
			"Red Alert", MB_OK);
		exit(0);
#else
		printf("\n");
		printf("                         Red Alert for TEN\n");
		printf("                     (c) 1996 Westwood Studios\n");
		printf("\n");
		exit(0);
#endif	// WIN32
	}
#endif	// TEN

#if(MPATH)
	//
	// Only allow the MPATH version of the game to run if the MPATH
	// or AllowSoloPlayOptions arguments are specified.
	//
	if (Session.AllowSolo==0 && Session.Type != GAME_MPATH) {
#ifdef WIN32
		MessageBox(NULL, "Red Alert for MPATH\n (c) 1996 Westwood Studios",
			"Red Alert", MB_OK);
		exit(0);
#else
		printf("\n");
		printf("                        Red Alert for MPATH\n");
		printf("                     (c) 1996 Westwood Studios\n");
		printf("\n");
		exit(0);
#endif	// WIN32
	}
#endif	// MPATH

#ifdef PORTABLE
		WindowsTimer = new WinTimerClass(60, FALSE);
#elif defined(WIN32)
		WindowsTimer = new WinTimerClass(60, FALSE);

		int time_test = WindowsTimer->Get_System_Tick_Count();
		Sleep (1000);
		if (WindowsTimer->Get_System_Tick_Count() == time_test){
			MessageBox(0, TEXT_ERROR_TIMER, TEXT_SHORT_TITLE, MB_OK|MB_ICONSTOP);
			return(EXIT_FAILURE);
		}
#else	//WIN32
		Init_Timer_System(60, true);
#endif	//WIN32
		RawFileClass cfile(CONFIG_FILE_NAME);

#ifndef WIN32
		Install_Keyboard_Interrupt(Get_RM_Keyboard_Address(), Get_RM_Keyboard_Size());
#endif	//WIN32

#ifdef NEVER
		Keyboard->IsLibrary = true;
		if (Debug_Flag) {
			Keyboard_Attributes_On(DEBUGINT);
		}
#endif

		Keyboard = new KeyboardClass();

#ifdef WIN32
		/*
		** If there is loads of memory then use uncompressed shapes
		*/
		Check_Use_Compressed_Shapes();
#endif

		/*
		** If there is not enough disk space free, don't allow the product to run.
		*/
		if (Disk_Space_Available() < INIT_FREE_DISK_SPACE) {

#ifdef PORTABLE
			// pretty unlikely, but print something anyway
			printf(TEXT_INSUFFICIENT);
			printf(TEXT_MUST_HAVE, INIT_FREE_DISK_SPACE / (1024 * 1024));
			printf("\n");
			if ( WindowsTimer )
				delete WindowsTimer;
			return (EXIT_FAILURE);
#elif defined(WIN32)
			char	disk_space_message [512];
			sprintf (disk_space_message, TEXT_CRITICALLY_LOW, (INIT_FREE_DISK_SPACE) / (1024 * 1024));
			int reply = MessageBox(NULL, disk_space_message, TEXT_SHORT_TITLE, MB_ICONQUESTION|MB_YESNO);
			if (reply == IDNO) {
				if ( WindowsTimer )
					delete WindowsTimer;
				return (EXIT_FAILURE);
			}
#else
			printf(TEXT_INSUFFICIENT);
			printf(TEXT_MUST_HAVE, INIT_FREE_DISK_SPACE / (1024 * 1024));
			printf("\n");
			if (Keyboard) Keyboard->Get();
//			Keyboard::IsLibrary = false;
			Remove_Keyboard_Interrupt();
			Remove_Timer_System();
			return(EXIT_FAILURE);
#endif
		}

#ifdef PORTABLE
		if (!cfile.Is_Available()) {
			// just create an empty config, we don't care about most of it anyway
			cfile.Create();
		}
#endif

		if (cfile.Is_Available()) {

			Read_Private_Config_Struct(cfile, &NewConfig);

#ifdef PORTABLE
			Read_Setup_Options( &cfile );

			Create_Main_Window( NULL , 0 , ScreenWidth , ScreenHeight );
			SoundOn = Audio_Init ( MainWindow , 16 , false , 11025*2 , 0 );
#elif defined(WIN32)

			/*
			** Set the options as requested by the ccsetup program
			*/
			Read_Setup_Options( &cfile );

			Create_Main_Window( instance , command_show , ScreenWidth , ScreenHeight );
			SoundOn = Audio_Init ( MainWindow , 16 , false , 11025*2 , 0 );
#else	//WIN32
			if (!Debug_Quiet) {
				Audio_Init(NewConfig.DigitCard,
						NewConfig.Port,
						NewConfig.IRQ,
						NewConfig.DMA,
						PLAYBACK_RATE_NORMAL,
//						(NewConfig.Speed) ? PLAYBACK_RATE_SLOW : PLAYBACK_RATE_NORMAL,
						NewConfig.BitsPerSample,
//						4,
						(Get_CPU() < 5) ? 3 : 5,
//						(NewConfig.Speed) ? 3 : 5,
						NewConfig.Reverse);
				SoundOn = true;
			} else {
				Audio_Init(0, -1, -1, -1, PLAYBACK_RATE_NORMAL, 8, 5, false);
			}
#endif	//WIN32


#ifdef WIN32
			#if defined(MPEGMOVIE) || defined(PORTABLE) // Denzil 6/10/98
			if (!InitDDraw())
				return (EXIT_FAILURE);
			#else
			BOOL video_success = FALSE;
			/*
			** Set 640x400 video mode. If its not available then try for 640x480
			*/
			if (ScreenHeight == 400) {
				if (Set_Video_Mode (MainWindow, ScreenWidth, ScreenHeight, 8)) {
					video_success = TRUE;
				} else {
					if (Set_Video_Mode (MainWindow, ScreenWidth, 480, 8)) {
						video_success = TRUE;
						ScreenHeight = 480;
					}
				}
			} else {
				if (Set_Video_Mode (MainWindow, ScreenWidth, ScreenHeight, 8)) {
					video_success = TRUE;
				}
			}

			if (!video_success) {
				MessageBox(MainWindow, TEXT_VIDEO_ERROR, TEXT_SHORT_TITLE, MB_ICONEXCLAMATION|MB_OK);
				if (WindowsTimer) delete WindowsTimer;
				//if (Palette) delete Palette;
				return (EXIT_FAILURE);
			}

			if (ScreenWidth==320) {
				VisiblePage.Init( ScreenWidth , ScreenHeight , NULL , 0 , (GBC_Enum)0);
				ModeXBuff.Init( ScreenWidth , ScreenHeight , NULL , 0 , (GBC_Enum)(GBC_VISIBLE | GBC_VIDEOMEM));
			} else {
				VisiblePage.Init( ScreenWidth , ScreenHeight , NULL , 0 , (GBC_Enum)(GBC_VISIBLE | GBC_VIDEOMEM));

				/*
				** Check that we really got a video memory page. Failure is fatal.
				*/
				memset (&surface_capabilities, 0, sizeof(surface_capabilities));
				VisiblePage.Get_DD_Surface()->GetCaps(&surface_capabilities);
				if (surface_capabilities.dwCaps & DDSCAPS_SYSTEMMEMORY) {
					/*
					** Aaaarrgghh!
					*/
					WWDebugString(TEXT_DDRAW_ERROR);WWDebugString("\n");
					MessageBox(MainWindow, TEXT_DDRAW_ERROR, TEXT_SHORT_TITLE, MB_ICONEXCLAMATION|MB_OK);
					if (WindowsTimer) delete WindowsTimer;
					return (EXIT_FAILURE);
				}

				/*
				** If we have enough left then put the hidpage in video memory unless...
				**
				** If there is no blitter then we will get better performance with a system
				** memory hidpage
				**
				** Use a system memory page if the user has specified it via the ccsetup program.
				*/
				unsigned video_memory = Get_Free_Video_Memory();
				unsigned video_capabilities = Get_Video_Hardware_Capabilities();
				if (video_memory < ScreenWidth*ScreenHeight ||
						(! (video_capabilities & VIDEO_BLITTER)) ||
						(video_capabilities & VIDEO_NO_HARDWARE_ASSIST) ||
						!VideoBackBufferAllowed) {
					HiddenPage.Init (ScreenWidth , ScreenHeight , NULL , 0 , (GBC_Enum)0);
				} else {
					//HiddenPage.Init (ScreenWidth , ScreenHeight , NULL , 0 , (GBC_Enum)0);
					HiddenPage.Init (ScreenWidth , ScreenHeight , NULL , 0 , (GBC_Enum)GBC_VIDEOMEM);

					/*
					** Make sure we really got a video memory hid page. If we didnt then things
					** will run very slowly.
					*/
					memset (&surface_capabilities, 0, sizeof(surface_capabilities));
					HiddenPage.Get_DD_Surface()->GetCaps(&surface_capabilities);
					if (surface_capabilities.dwCaps & DDSCAPS_SYSTEMMEMORY) {

						/*
						** Oh dear, big trub. This must be an IBM crAptiva or something similarly cruddy.
						** We must redo the Hidden Page as system memory.
						*/
						AllSurfaces.Remove_DD_Surface(HiddenPage.Get_DD_Surface());  // Remove the old surface from the AllSurfaces list
						HiddenPage.Get_DD_Surface()->Release();
						HiddenPage.Init (ScreenWidth , ScreenHeight , NULL , 0 , (GBC_Enum)0);
					} else {
						VisiblePage.Attach_DD_Surface(&HiddenPage);
					}
				}
			}

			ScreenHeight = 400;

			if (VisiblePage.Get_Height() == 480) {
				SeenBuff.Attach(&VisiblePage, 0, 40, 640, 400);
				HidPage.Attach(&HiddenPage, 0, 40, 640, 400);
			} else {
				SeenBuff.Attach(&VisiblePage, 0, 0, 640, 400);
				HidPage.Attach(&HiddenPage, 0, 0, 640, 400);
			}
			#endif // MPEGMOVIE - Denzil 6/10/98
			
			Options.Adjust_Variables_For_Resolution();

			/*
			** Install the memory error handler
			*/
			Memory_Error = &Memory_Error_Handler;

			WindowList[0][WINDOWWIDTH] 	= SeenBuff.Get_Width();
			WindowList[0][WINDOWHEIGHT]	= SeenBuff.Get_Height();
			WindowList[WINDOW_EDITOR][WINDOWWIDTH] = SeenBuff.Get_Width();
			WindowList[WINDOW_EDITOR][WINDOWHEIGHT]= SeenBuff.Get_Height();

			WWMouse = new WWMouseClass(&SeenBuff, 48, 48);
			MouseInstalled = TRUE;

			CDFileClass::Set_CD_Drive (CDList.Get_First_CD_Drive());

#else	//WIN32

			Options.Adjust_Variables_For_Resolution();
			if (!Special.IsFromInstall) {
				BlackPalette.Set();
//				Set_Palette(Palette);
				Set_Video_Mode(MCGA_MODE);
			}
			MouseInstalled = Install_Mouse(32, 24, 320, 200);
#endif	//WIN32

			/*
			** See if we should run the intro
			*/
			INIClass ini;
			ini.Load(cfile);

			/*
			**	Check for forced intro movie run disabling. If the conquer
			**	configuration file says "no", then don't run the intro.
			** Don't do this for TEN & MPath.
			*/
			if (!Special.IsFromInstall && Session.Type != GAME_TEN &&
				Session.Type != GAME_MPATH) {
				Special.IsFromInstall = ini.Get_Bool("Intro", "PlayIntro", true);
			}
			SlowPalette = ini.Get_Bool("Options", "SlowPalette", false);

			/*
			** Regardless of whether we should run it or not, here we're
			** gonna change it to say "no" in the future.
			*/
			if (Special.IsFromInstall) {
				BreakoutAllowed = true;
//				BreakoutAllowed = false;
				ini.Put_Bool("Intro", "PlayIntro", false);
				ini.Save(cfile);
			}

#ifndef WOLAPI_INTEGRATION
#ifdef _WIN32
			/*
			** If WChat has been trying to send us a game start packet then receive it and
			** flag that we were spawned from WCHat so we dont play the into movie.
			*/
			if (DDEServer.Get_MPlayer_Game_Info()){
				Check_From_WChat(NULL);
			}else{
				//Check_From_WChat("C&CSPAWN.INI");
				//if (Special.IsFromWChat){
				//	DDEServer.Disable();
				//}
			}
#endif	//WIN32
#endif
			/*
			**	If the intro is being run for the first time, then don't
			**	allow breaking out of it with the <ESC> key.
			*/
			if (Special.IsFromInstall) {
				BreakoutAllowed = true;
//				BreakoutAllowed = false;
			}

			Memory_Error_Exit = Print_Error_End_Exit;

			Main_Game(argc, argv);

			#ifdef MPEGMOVIE // Denzil 6/15/98
			if (MpgSettings != NULL)
				delete MpgSettings;
	
			#ifdef MCIMPEG
			if (MciMovie != NULL)
				delete MciMovie;
			#endif
			#endif
			
#ifdef WIN32
			VisiblePage.Clear();
			HiddenPage.Clear();
#else	//WIN32
			SeenPage.Clear();
			Set_Video_Mode(RESET_MODE);
#endif	//WIN32
			Memory_Error_Exit = Print_Error_Exit;

#ifdef WIN32
			/*
			** Flag that this is a clean shutdown (not killed with Ctrl-Alt-Del)
			*/
			ReadyToQuit = 1;

			/*
			** Post a message to our message handler to tell it to clean up.
			*/
#ifdef PORTABLE
			Platform_Send_Quit();
#else
			PostMessage(MainWindow, WM_DESTROY, 0, 0);
#endif

			/*
			** Wait until the message handler has dealt with the message
			*/
			do
			{
				Keyboard->Check();
			}while (ReadyToQuit == 1);

			return (EXIT_SUCCESS);

#else	//WIN32
			Remove_Mouse();
			Sound_End();
#endif	//WIN32
		} else {
			puts(TEXT_SETUP_FIRST);
			Keyboard->Get();
		}

#ifdef WIN32
		if (WindowsTimer) {
		 	delete WindowsTimer;
		 	WindowsTimer = NULL;
		}

#else	//WIN32
		Remove_Keyboard_Interrupt();
		Remove_Timer_System();
#endif	//WIN32
	}
	/*
	**	Restore the current drive and directory.
	*/
#ifndef WIN32
	_dos_setdrive(olddrive, &drivecount);
	chdir(oldpath);
#endif	//WIN32
	return(EXIT_SUCCESS);
}

// Note: ra_game_main is the actual entry point called by Rust.
// It's defined by renaming main() above when RUST_ENTRY is defined.
// The standalone executable defines its own main() that calls ra_game_main().

/* Initialize DirectDraw and surfaces */
bool InitDDraw(void)
	{
	printf("InitDDraw: entered, ScreenWidth=%d ScreenHeight=%d\n", ScreenWidth, ScreenHeight);
	fflush(stdout);
#ifndef PORTABLE
	DDSCAPS	surface_capabilities;
#endif
	bool video_success = false;

	/* Set 640x400 video mode. If its not available then try for 640x480 */
	printf("InitDDraw: calling Set_Video_Mode\n");
	fflush(stdout);
	if (ScreenHeight == 400)
		{
		if (Set_Video_Mode(MainWindow, ScreenWidth, ScreenHeight, 8))
			{
			video_success = true;
			}
		else
			{
			if (Set_Video_Mode(MainWindow, ScreenWidth, 480, 8))
				{
				video_success = true;
				ScreenHeight = 480;
				}
			}
		}
	else
		{
		if (Set_Video_Mode(MainWindow, ScreenWidth, ScreenHeight, 8))
			{
			video_success = true;
			}
		}
	printf("InitDDraw: Set_Video_Mode done, video_success=%d\n", video_success);
	fflush(stdout);

	if (!video_success)
		{
#ifndef PORTABLE // this can't fail in platform library (because we don't do anything)
		MessageBox(MainWindow, TEXT_VIDEO_ERROR, TEXT_SHORT_TITLE, MB_ICONEXCLAMATION|MB_OK);
#endif
		if (WindowsTimer)
			delete WindowsTimer;

		return false;
		}

	printf("InitDDraw: initializing pages\n");
	fflush(stdout);
#ifndef PORTABLE
	if (ScreenWidth == 320)
		{
		VisiblePage.Init(ScreenWidth, ScreenHeight, NULL, 0, (GBC_Enum)0);
		ModeXBuff.Init(ScreenWidth, ScreenHeight, NULL, 0, (GBC_Enum)(GBC_VISIBLE|GBC_VIDEOMEM));
		}
	else
#endif
		{
		printf("InitDDraw: VisiblePage.Init\n");
		fflush(stdout);
		VisiblePage.Init(ScreenWidth, ScreenHeight, NULL, 0, (GBC_Enum)(GBC_VISIBLE|GBC_VIDEOMEM));
		printf("InitDDraw: VisiblePage.Init done\n");
		fflush(stdout);
#ifdef PORTABLE
		printf("InitDDraw: HiddenPage.Init\n");
		fflush(stdout);
		HiddenPage.Init(ScreenWidth, ScreenHeight, NULL, 0, (GBC_Enum)0);
		printf("InitDDraw: HiddenPage.Init done\n");
		fflush(stdout);
#else
		/* Check that we really got a video memory page. Failure is fatal. */
		memset(&surface_capabilities, 0, sizeof(surface_capabilities));
		VisiblePage.Get_DD_Surface()->GetCaps(&surface_capabilities);

		if (surface_capabilities.dwCaps & DDSCAPS_SYSTEMMEMORY)
			{
			/* Aaaarrgghh! */
			WWDebugString(TEXT_DDRAW_ERROR);WWDebugString("\n");
			MessageBox(MainWindow, TEXT_DDRAW_ERROR, TEXT_SHORT_TITLE, MB_ICONEXCLAMATION|MB_OK);

			if (WindowsTimer)
				delete WindowsTimer;
				
			return false;
			}

		/* If we have enough left then put the hidpage in video memory unless...
		 *
		 * If there is no blitter then we will get better performance with a system
		 * memory hidpage
		 *
		 * Use a system memory page if the user has specified it via the ccsetup program.
		 */
		unsigned video_memory = Get_Free_Video_Memory();
		unsigned video_capabilities = Get_Video_Hardware_Capabilities();

		if (video_memory < ScreenWidth * ScreenHeight
				|| (!(video_capabilities & VIDEO_BLITTER))
				|| (video_capabilities & VIDEO_NO_HARDWARE_ASSIST)
				|| !VideoBackBufferAllowed)
			{
			HiddenPage.Init(ScreenWidth, ScreenHeight, NULL, 0, (GBC_Enum)0);
			}
		else
			{
			HiddenPage.Init(ScreenWidth, ScreenHeight, NULL, 0, (GBC_Enum)GBC_VIDEOMEM);

			/* Make sure we really got a video memory hid page. If we didnt then things
			 * will run very slowly.
			 */
			memset(&surface_capabilities, 0, sizeof(surface_capabilities));
			HiddenPage.Get_DD_Surface()->GetCaps(&surface_capabilities);
			
			if (surface_capabilities.dwCaps & DDSCAPS_SYSTEMMEMORY)
				{
				/* Oh dear, big trub. This must be an IBM crAptiva or something similarly cruddy.
				 * We must redo the Hidden Page as system memory.
				 */
				AllSurfaces.Remove_DD_Surface(HiddenPage.Get_DD_Surface());  // Remove the old surface from the AllSurfaces list
				HiddenPage.Get_DD_Surface()->Release();
				HiddenPage.Init(ScreenWidth, ScreenHeight, NULL, 0, (GBC_Enum)0);
				}
			else
				{
				VisiblePage.Attach_DD_Surface(&HiddenPage);
				}
			}
#endif
		}

	printf("InitDDraw: attaching buffers\n");
	fflush(stdout);
	if(ScreenHeight	== 480)
		ScreenHeight = 400;

	int yoff = VisiblePage.Get_Height() == 480 ? 40 : 0;
	printf("InitDDraw: yoff=%d\n", yoff);
	fflush(stdout);

	printf("InitDDraw: SeenBuff.Attach\n");
	fflush(stdout);
	SeenBuff.Attach(&VisiblePage, 0, yoff, ScreenWidth, ScreenHeight);
	printf("InitDDraw: HidPage.Attach\n");
	fflush(stdout);
	HidPage.Attach(&HiddenPage, 0, yoff, ScreenWidth, ScreenHeight);
	printf("InitDDraw: done, returning true\n");
	fflush(stdout);

	return true;
	}


/***********************************************************************************************
 * Prog_End -- Cleans up library systems in prep for game exit.                                *
 *                                                                                             *
 *    This routine should be called before the game terminates. It handles cleaning up         *
 *    library systems so that a graceful return to the host operating system is achieved.      *
 *                                                                                             *
 * INPUT:   none                                                                               *
 *                                                                                             *
 * OUTPUT:  none                                                                               *
 *                                                                                             *
 * WARNINGS:   none                                                                            *
 *                                                                                             *
 * HISTORY:                                                                                    *
 *   03/20/1995 JLB : Created.                                                                 *
 *=============================================================================================*/
#ifdef WIN32
void __cdecl Prog_End(void)
{
	Sound_End();
	if (WWMouse) {
		delete WWMouse;
		WWMouse = NULL;
	}
	if (WindowsTimer) {
		 delete WindowsTimer;
		 WindowsTimer = NULL;
	}
}
#else	//WIN32

void Prog_End(void)
{
	if (Session.Type == GAME_MODEM || Session.Type == GAME_NULL_MODEM) {
		NullModem.Change_IRQ_Priority(0);
	}

	Set_Video_Mode(RESET_MODE);
	Remove_Keyboard_Interrupt();
	Remove_Mouse();
	Sound_End();
	Remove_Timer_System();
}
#endif	//WIN32


void Print_Error_End_Exit(char * string)
{
	Prog_End();
	printf( "%s\n", string );
	exit(1);
}


void Print_Error_Exit(char * string)
{
	printf( "%s\n", string );
	exit(1);
}







/***********************************************************************************************
 * Emergency_Exit -- Function to call when we want to exit unexpectedly.                       *
 *                   Use this function instead of exit(n) so everything is properly cleaned up.*
 *                                                                                             *
 *                                                                                             *
 * INPUT:    Code to return to the OS                                                          *
 *                                                                                             *
 * OUTPUT:   Nothing                                                                           *
 *                                                                                             *
 * WARNINGS: None                                                                              *
 *                                                                                             *
 * HISTORY:                                                                                    *
 *    3/13/97 1:32AM ST : Created                                                              *
 *=============================================================================================*/
void Emergency_Exit ( int code )
{

#ifdef WIN32

	/*
	** Clear out the video buffers so we dont glitch when we lose focus
	*/
	VisiblePage.Clear();
	HiddenPage.Clear();
	BlackPalette.Set();
	Memory_Error_Exit = Print_Error_Exit;

	/*
	** Flag that this is an emergency shut down - not a clean shutdown but
	** not killed with Ctrl-Alt-Del either.
	*/
	ReadyToQuit = 3;

	/*
	** Post a message to our message handler to tell it to clean up.
	*/
#ifdef PORTABLE
			Platform_Send_Quit();
#else
	PostMessage(MainWindow, WM_DESTROY, 0, 0);
#endif

	/*
	** Wait until the message handler has dealt with the message
	*/
	do
	{
		Keyboard->Check();
	}while (ReadyToQuit == 3);


#else	//WIN32
	/*
	** Do the DOS end
	*/
	Prog_End();

#endif	//WIN32

	exit ( code );
}

#ifdef USE_RUST_EVENTS
/***********************************************************************************************
 * Game_Init_For_Rust -- Initialize game for Rust event loop mode (Phase 1.4)                  *
 *                                                                                             *
 *    This function performs all game initialization when Rust owns the event loop.            *
 *    Window and platform are already initialized by Rust before this is called.               *
 *                                                                                             *
 * INPUT:   argc, argv -- command line arguments                                               *
 *                                                                                             *
 * OUTPUT:  0 on success, non-zero on failure                                                  *
 *                                                                                             *
 * HISTORY:                                                                                    *
 *    01/18/2026 : Created for Phase 1.4 Rust event loop                                       *
 *=============================================================================================*/

// State for Rust event loop mode
static bool RustMode_BasicInitDone = false;  // Basic setup (video, audio) complete
static bool RustMode_GameInitialized = false;  // Init_Game complete
static bool RustMode_InGame = false;
static bool RustMode_FirstSelect = true;
static int RustMode_Argc = 0;
static char **RustMode_Argv = nullptr;

// External variables from conquer.cpp
extern char TeamEvent;
extern char TeamNumber;
extern char FormationEvent;

// External functions from nondosstub.cpp (C++ linkage, declared outside extern "C")
extern void Focus_Loss(void);
extern void Focus_Restore(void);

extern "C" int Game_Init_For_Rust(int argc, char **argv)
{
	printf("Game_Init_For_Rust: Starting initialization\n");
	fflush(stdout);

	// Parse command line (sets up Session.Type, debug flags, etc.)
	printf("Game_Init_For_Rust: calling Parse_Command_Line\n");
	fflush(stdout);
	if (!Parse_Command_Line(argc, argv)) {
		printf("Game_Init_For_Rust: Parse_Command_Line failed\n");
		fflush(stdout);
		return -1;
	}
	printf("Game_Init_For_Rust: Parse_Command_Line succeeded\n");
	fflush(stdout);

	// Create timer system
	printf("Game_Init_For_Rust: creating timer\n");
	fflush(stdout);
	WindowsTimer = new WinTimerClass(60, FALSE);
	printf("Game_Init_For_Rust: timer created\n");
	fflush(stdout);

	// Create config file if needed
	printf("Game_Init_For_Rust: opening config file\n");
	fflush(stdout);
	RawFileClass cfile(CONFIG_FILE_NAME);
#ifdef PORTABLE
	if (!cfile.Is_Available()) {
		cfile.Create();
	}
#endif

	if (!cfile.Is_Available()) {
		printf("Game_Init_For_Rust: Config file not available\n");
		fflush(stdout);
		return -2;
	}
	printf("Game_Init_For_Rust: config file available\n");
	fflush(stdout);

	// Create keyboard
	printf("Game_Init_For_Rust: creating keyboard\n");
	fflush(stdout);
	Keyboard = new KeyboardClass();
	printf("Game_Init_For_Rust: keyboard created\n");
	fflush(stdout);

	// Read configuration
	printf("Game_Init_For_Rust: reading config\n");
	fflush(stdout);
	Read_Private_Config_Struct(cfile, &NewConfig);
	Read_Setup_Options(&cfile);
	printf("Game_Init_For_Rust: config read\n");
	fflush(stdout);

	// NOTE: Window is already created by Rust and platform is already initialized
	// via platform_init_with_window(), so we skip Create_Main_Window here.

	// Set up focus callbacks (normally done in Create_Main_Window/compatstubs.cpp)
	printf("Game_Init_For_Rust: setting up focus callbacks\n");
	fflush(stdout);
	Misc_Focus_Loss_Function = &Focus_Loss;
	Misc_Focus_Restore_Function = &Focus_Restore;

	// Initialize audio (MainWindow is already set by sdl_init_with_window)
	printf("Game_Init_For_Rust: initializing audio\n");
	fflush(stdout);
	SoundOn = Audio_Init(MainWindow, 16, false, 11025*2, 0);
	printf("Game_Init_For_Rust: audio done, SoundOn=%d, SampleType=%d\n", SoundOn, SampleType);
	fflush(stdout);

	// Initialize video surfaces
	printf("Game_Init_For_Rust: calling InitDDraw\n");
	fflush(stdout);
	if (!InitDDraw()) {
		printf("Game_Init_For_Rust: InitDDraw failed\n");
		fflush(stdout);
		return -3;
	}
	printf("Game_Init_For_Rust: InitDDraw succeeded\n");
	fflush(stdout);

	// Adjust options for resolution
	printf("Game_Init_For_Rust: adjusting options\n");
	fflush(stdout);
	Options.Adjust_Variables_For_Resolution();

	// Set up memory error handler
	Memory_Error = &Memory_Error_Handler;

	// Set up window list
	printf("Game_Init_For_Rust: setting window list\n");
	fflush(stdout);
	WindowList[0][WINDOWWIDTH] = SeenBuff.Get_Width();
	WindowList[0][WINDOWHEIGHT] = SeenBuff.Get_Height();
	WindowList[WINDOW_EDITOR][WINDOWWIDTH] = SeenBuff.Get_Width();
	WindowList[WINDOW_EDITOR][WINDOWHEIGHT] = SeenBuff.Get_Height();

	// Create mouse
	printf("Game_Init_For_Rust: creating mouse\n");
	fflush(stdout);
	WWMouse = new WWMouseClass(&SeenBuff, 48, 48);
	MouseInstalled = TRUE;
	printf("Game_Init_For_Rust: mouse created\n");
	fflush(stdout);

	// Set up CD drive
	printf("Game_Init_For_Rust: setting up CD drive\n");
	fflush(stdout);
	CDFileClass::Set_CD_Drive(CDList.Get_First_CD_Drive());
	printf("Game_Init_For_Rust: CD drive set\n");
	fflush(stdout);

	// Load INI settings
	printf("Game_Init_For_Rust: loading INI\n");
	fflush(stdout);
	INIClass ini;
	ini.Load(cfile);
	if (!Special.IsFromInstall && Session.Type != GAME_TEN && Session.Type != GAME_MPATH) {
		Special.IsFromInstall = ini.Get_Bool("Intro", "PlayIntro", true);
	}
	SlowPalette = ini.Get_Bool("Options", "SlowPalette", false);

	if (Special.IsFromInstall) {
		BreakoutAllowed = true;
		ini.Put_Bool("Intro", "PlayIntro", false);
		ini.Save(cfile);
	}
	printf("Game_Init_For_Rust: INI loaded\n");
	fflush(stdout);

	Memory_Error_Exit = Print_Error_End_Exit;

	// Store argc/argv for Init_Game which will be called from frame tick
	RustMode_Argc = argc;
	RustMode_Argv = argv;

	// Mark basic init as done - Init_Game and Select_Game will be called from game_frame_tick
	// This is necessary because those functions display things and need the event loop running
	RustMode_BasicInitDone = true;

	printf("Game_Init_For_Rust: Basic initialization complete (Init_Game deferred to event loop)\n");
	fflush(stdout);
	return 0;
}

/***********************************************************************************************
 * Game_Frame_Tick_For_Rust -- Process one game frame for Rust event loop mode                 *
 *                                                                                             *
 *    Called by Rust for each frame. Handles Main_Loop and game restart via Select_Game.       *
 *                                                                                             *
 * OUTPUT:  0 = continue, 1 = game wants to quit                                               *
 *=============================================================================================*/
extern "C" int Game_Frame_Tick_For_Rust(void)
{
	if (!RustMode_BasicInitDone) {
		return 1;  // Basic init not done, quit
	}

	// First call: complete initialization (Init_Game, Select_Game)
	// These are deferred to here because they display things and need the event loop running
	if (!RustMode_GameInitialized) {
		printf("Game_Frame_Tick_For_Rust: Calling Init_Game (deferred)\n");
		fflush(stdout);

		// Initialize game resources (mixfiles, heaps, etc.)
		if (!Init_Game(RustMode_Argc, RustMode_Argv)) {
			printf("Game_Frame_Tick_For_Rust: Init_Game failed\n");
			fflush(stdout);
			return 1;
		}
		printf("Game_Frame_Tick_For_Rust: Init_Game succeeded\n");
		fflush(stdout);

		RustMode_GameInitialized = true;
		RustMode_InGame = false;  // Need to call Select_Game
		return 0;  // Continue to next frame
	}

	if (!RustMode_InGame) {
		printf("Game_Frame_Tick_For_Rust: Calling Select_Game\n");
		fflush(stdout);

		// Show menu and select game
		if (!Select_Game(RustMode_FirstSelect)) {
			printf("Game_Frame_Tick_For_Rust: User quit at menu\n");
			fflush(stdout);
			return 1;  // User chose to exit
		}
		RustMode_FirstSelect = false;

		printf("Game_Frame_Tick_For_Rust: Select_Game succeeded, setting up game\n");
		fflush(stdout);

		// Setup code from Main_Game
		ScenarioInit = 0;
		ChronalVortex.Stop();
		ChronalVortex.Setup_Remap_Tables(Scen.Theater);
		GamePalette.Set(FADE_PALETTE_MEDIUM);
		Keyboard->Clear();

		if (Session.Play) {
			Hide_Mouse();
			TeamEvent = 0;
			TeamNumber = 0;
			FormationEvent = 0;
		} else {
			Show_Mouse();
		}

		RustMode_InGame = true;
	}

	// Check if quit was requested (window close button or in-game menu)
	if (ReadyToQuit) {
		printf("Game_Frame_Tick_For_Rust: ReadyToQuit flag set, initiating graceful shutdown\n");
		fflush(stdout);

		// Graceful shutdown: fade audio and clear screen
		// Use fast fade (not FADE_PALETTE_SLOW) to avoid 500ms blocking delay during shutdown
		Theme.Fade_Out();
		BlackPalette.Set(FADE_PALETTE_FAST);
		VisiblePage.Clear();

		printf("Game_Frame_Tick_For_Rust: Shutdown sequence complete, returning quit signal\n");
		fflush(stdout);
		return 1;  // Signal quit to Rust event loop
	}

	// TimeQuake handling
#ifdef FIXIT_CSII
	TimeQuake = PendingTimeQuake;
	PendingTimeQuake = false;
#else
	TimeQuake = false;
#endif

	// Run one frame
	bool scenario_ended = Main_Loop();

	// Handle special dialogs
	if (SpecialDialog != SDLG_NONE) {
		switch (SpecialDialog) {
			case SDLG_SPECIAL:
				Map.Help_Text(TXT_NONE);
				Map.Override_Mouse_Shape(MOUSE_NORMAL, false);
				Special_Dialog();
				Map.Revert_Mouse_Shape();
				SpecialDialog = SDLG_NONE;
				break;

			case SDLG_OPTIONS:
				Map.Help_Text(TXT_NONE);
				Map.Override_Mouse_Shape(MOUSE_NORMAL, false);
				Options.Process();
				Map.Revert_Mouse_Shape();
				SpecialDialog = SDLG_NONE;
				break;

			case SDLG_SURRENDER:
				Map.Help_Text(TXT_NONE);
				Map.Override_Mouse_Shape(MOUSE_NORMAL, false);
				if (Surrender_Dialog(TXT_SURRENDER)) {
					OutList.Add(EventClass(EventClass::DESTRUCT));
				}
				SpecialDialog = SDLG_NONE;
				Map.Revert_Mouse_Shape();
				break;

			default:
				break;
		}
	}

	if (scenario_ended) {
		// Scenario is done - do cleanup from Main_Game
		BlackPalette.Set(FADE_PALETTE_SLOW);
		VisiblePage.Clear();

		// Clean up recording/playback
		if (Session.Record || Session.Play) {
			Session.RecordFile.Close();
		}

		// Shut down modem/network if needed
		if (Session.Type == GAME_NULL_MODEM || Session.Type == GAME_MODEM) {
			if (!Session.Play) {
				Modem_Signoff();
			}
		} else if (Session.Type == GAME_IPX) {
			if (!Session.Play) {
				Shutdown_Network();
			}
		}

		RustMode_InGame = false;
		// Don't return 1 yet - let Select_Game happen on next frame
	}

	return 0;  // Continue
}

/***********************************************************************************************
 * Game_Shutdown_For_Rust -- Clean up game for Rust event loop mode                            *
 *=============================================================================================*/
extern "C" void Game_Shutdown_For_Rust(void)
{
	printf("Game_Shutdown_For_Rust: Cleaning up\n");

	VisiblePage.Clear();
	HiddenPage.Clear();
	Memory_Error_Exit = Print_Error_Exit;

	Prog_End();

	RustMode_GameInitialized = false;
	RustMode_InGame = false;
}
#endif // USE_RUST_EVENTS











#ifdef WIN32

/***********************************************************************************************
 * Read_Setup_Options -- Read stuff in from the INI file that we need to know sooner           *
 *                                                                                             *
 *                                                                                             *
 *                                                                                             *
 * INPUT:    Ptr to config file class                                                          *
 *                                                                                             *
 * OUTPUT:   Nothing                                                                           *
 *                                                                                             *
 * WARNINGS: None                                                                              *
 *                                                                                             *
 * HISTORY:                                                                                    *
 *    6/7/96 4:09PM ST : Created                                                               *
 *   09/30/1996 JLB : Uses INI class.                                                          *
 *=============================================================================================*/
void Read_Setup_Options( RawFileClass *config_file )
{
	if (config_file->Is_Available()) {

		INIClass ini;

		ini.Load(*config_file);

		/*
		** Read in the boolean options
		*/
		VideoBackBufferAllowed = ini.Get_Bool("Options", "VideoBackBuffer", true);
		AllowHardwareBlitFills = ini.Get_Bool("Options", "HardwareFills", true);

#ifndef LORES
		ScreenHeight = ini.Get_Bool("Options", "Resolution", false) ? 480 : 400;
#endif

		/*
		** See if an alternative socket number has been specified
		*/
		int socket = ini.Get_Int("Options", "Socket", 0);
		if (socket >0 ) {
			socket += 0x4000;
			if (socket >= 0x4000 && socket < 0x8000) {
				Ipx.Set_Socket (socket);
			}
		}

		/*
		** See if a destination network has been specified
		*/
		char netbuf [512];
		memset(netbuf, 0, sizeof(netbuf));
		char * netptr = netbuf;
		bool found = ini.Get_String("Options", "DestNet", NULL, netbuf, sizeof(netbuf));

		if (found && netptr != NULL && strlen(netbuf)) {
			NetNumType net;
			NetNodeType node;

			/*
			** Scan the string, pulling off each address piece
			*/
			int i = 0;
			char * p = strtok(netbuf,".");
			int x;
			while (p != NULL) {
				sscanf(p,"%x",&x);			// convert from hex string to int
				if (i < 4) {
					net[i] = (char)x;			// fill NetNum
				} else {
					node[i-4] = (char)x;		// fill NetNode
				}
				i++;
				p = strtok(NULL,".");
			}

			/*
			** If all the address components were successfully read, fill in the
			** BridgeNet with a broadcast address to the network across the bridge.
			*/
			if (i >= 4) {
				Session.IsBridge = 1;
				memset(node, 0xff, 6);
				Session.BridgeNet = IPXAddressClass(net, node);
			}
		}
	}
}

#ifndef WINSOCK_IPX // this is only used by ipx95
void Get_OS_Version (void)
{
#ifdef _WIN32
	WindowsNT = ((GetVersion() & 0x80000000) == 0) ? true : false;
#endif

#if (0)
	OSVERSIONINFO	osversion;
	if ( GetVersionEx (&osversion) ){
		WindowsNT = (osversion.dwPlatformId == VER_PLATFORM_WIN32_NT) ? true : false;
		OutputDebugString ("RA95 - Got OS version\n");
	}else{
		OutputDebugString ("RA95 - Failed to get OS version\n");
		char fuck [128];
		sprintf (fuck,"RA95 - Error code is %d\n", GetLastError());
		OutputDebugString (fuck);

	}
#endif	//(0)

}
#endif


#endif	//WIN32


