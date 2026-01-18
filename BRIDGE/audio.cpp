#include <algorithm>
#include <cassert>
#include <cstring>

#include "audio.h"
#include "file.h"
#include "memflag.h"

// Rust audio FFI declarations
extern "C" {
    int rust_audio_init(int sample_rate, int stereo);
    void rust_audio_shutdown();
    int rust_play_sample(const void *sample, int priority, int volume, short panloc);
    int rust_play_sample_handle(const void *sample, int priority, int volume, short panloc, int handle);
    void rust_stop_sample(int handle);
    int rust_sample_status(int handle);
    int rust_is_sample_playing(const void *sample);
    void rust_stop_sample_playing(const void *sample);
    int rust_file_stream_sample_vol(const char *filename, int volume, int real_time_start);
    void rust_sound_callback();
    int rust_set_score_vol(int volume);
    void rust_fade_sample(int handle, int ticks);
    int rust_get_free_sample_handle(int priority);
    int rust_get_digi_handle();
    int rust_start_primary_sound_buffer(int forced);
    void rust_stop_primary_sound_buffer();
    uint32_t rust_get_audio_device();
    void *rust_get_audio_spec();
    void *rust_get_audio_callback_ptr();
}

// C wrappers for file I/O functions (Rust needs extern "C" linkage)
// These call the C++ functions from file.h
extern "C" int C_Open_File(const char *filename, int mode)
{
    return Open_File(filename, mode);
}

extern "C" int C_Read_File(int handle, void *buf, int bytes)
{
    return (int)Read_File(handle, buf, (unsigned long)bytes);
}

extern "C" void C_Close_File(int handle)
{
    Close_File(handle);
}

// original code has 5 for windows, 4 for dos
// effectively one less as one is used to track streaming from disk
#define	MAX_SFX	4

enum SCompressType : uint8_t
{
	SCOMP_NONE=0,			// No compression -- raw data.
	SCOMP_WESTWOOD=1,		// Special sliding window delta compression.
	SCOMP_SONARC=33,		// Sonarc frame compression.
	SCOMP_SOS=99			// SOS frame compression.
};

static const int8_t ima_adpcm_index_table[] = {
    -1, -1, -1, -1, 2, 4, 6, 8,
    -1, -1, -1, -1, 2, 4, 6, 8
};

static const int16_t ima_adpcm_step_table[89] = {
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17,
    19, 21, 23, 25, 28, 31, 34, 37, 41, 45,
    50, 55, 60, 66, 73, 80, 88, 97, 107, 118,
    130, 143, 157, 173, 190, 209, 230, 253, 279, 307,
    337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
    876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358,
    5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899,
    15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767
};

static const int8_t ww_2bitdecode[] = {-2,-1,0,1};
static const int8_t ww_4bitdecode[] = {-9,-8,-6,-5,-4,-3,-2,-1,0,1,2,3,4,5,6,8};

SFX_Type SoundType;
Sample_Type SampleType;

int StreamLowImpact;

int File_Stream_Sample_Vol(char const *filename, int volume, bool real_time_start)
{
    printf("File_Stream_Sample_Vol: calling rust_file_stream_sample_vol filename=%s volume=%d\n", filename, volume);
    return rust_file_stream_sample_vol(filename, volume, real_time_start ? 1 : 0);
}

void Sound_Callback(void)
{
    rust_sound_callback();
}

bool Audio_Init(void * window, int bits_per_sample, bool stereo, int rate, int reverse_channels)
{
    (void)window;
    (void)bits_per_sample;
    (void)reverse_channels;
    if (rust_audio_init(rate, stereo ? 1 : 0)) {
        SoundType = SFX_CPAL;
        SampleType = SAMPLE_CPAL;
        return true;
    }
    return false;
}

void Sound_End(void)
{
    rust_audio_shutdown();
}

void Stop_Sample(int handle)
{
    rust_stop_sample(handle);
}

bool Sample_Status(int handle)
{
    return rust_sample_status(handle) != 0;
}

bool Is_Sample_Playing(void const * sample)
{
    return rust_is_sample_playing(sample) != 0;
}

void Stop_Sample_Playing(void const * sample)
{
    rust_stop_sample_playing(sample);
}

int Play_Sample(void const *sample, int priority, int volume, signed short panloc)
{
    printf("Play_Sample: calling rust_play_sample sample=%p priority=%d volume=%d\n", sample, priority, volume);
    return rust_play_sample(sample, priority, volume, panloc);
}

int Play_Sample_Handle(void const *sample, int priority, int volume, signed short panloc, int id)
{
    return rust_play_sample_handle(sample, priority, volume, panloc, id);
}

int Set_Score_Vol(int volume)
{
    return rust_set_score_vol(volume);
}

void Fade_Sample(int handle, int ticks)
{
    rust_fade_sample(handle, ticks);
}

int Get_Free_Sample_Handle(int priority)
{
    return rust_get_free_sample_handle(priority);
}

int Get_Digi_Handle(void)
{
    return rust_get_digi_handle();
}

bool Start_Primary_Sound_Buffer(bool forced)
{
    return rust_start_primary_sound_buffer(forced ? 1 : 0) != 0;
}

void Stop_Primary_Sound_Buffer(void)
{
    rust_stop_primary_sound_buffer();
}

uint32_t Get_Audio_Device()
{
    return rust_get_audio_device();
}

void *Get_Audio_Spec()
{
    return rust_get_audio_spec();
}

AudioCallback *Get_Audio_Callback_Ptr()
{
    return (AudioCallback *)rust_get_audio_callback_ptr();
}

// TD
// used for nod ending
static long Sample_Read(int fh, void *buffer, long size)
{
	AUDHeaderType RawHeader;
	void *outbuffer;				// Pointer to start of raw data.
	long actual_bytes_read;	// Actual bytes read in, including header

	if (!buffer || fh == WW_ERROR || size <= sizeof(RawHeader))
        return 0;

	size -= sizeof(RawHeader);
	outbuffer = Add_Long_To_Pointer(buffer, sizeof(RawHeader));
  	actual_bytes_read = Read_File(fh, &RawHeader, sizeof(RawHeader));
	actual_bytes_read += Read_File(fh, outbuffer, MIN(size, RawHeader.Size));
	Mem_Copy(&RawHeader, buffer, sizeof(RawHeader));
	return actual_bytes_read;
}

void *Load_Sample(char const *filename)
{
	void *buffer = NULL;
	long size;
	int fh;

	if(!filename || !Find_File(filename))
		return NULL;

	fh = Open_File(filename, READ);
	if(fh != WW_ERROR) {
		size = File_Size(fh) + sizeof(AUDHeaderType);
		buffer = Alloc(size, MEM_NORMAL);

		if(buffer)
			Sample_Read(fh, buffer, size);

		Close_File(fh);
	}
	return buffer;
}

void Free_Sample(void const *sample)
{
    if(sample)
    {
        Stop_Sample_Playing(sample);
        Free(sample);
    }
}
