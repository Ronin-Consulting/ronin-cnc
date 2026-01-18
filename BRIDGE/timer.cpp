#include <stdio.h>
#include <chrono>
#include <thread>
#include <atomic>
#include "timer.h"

bool TimerSystemOn = false;

// Start time for Get_Time_Ms()
static std::chrono::steady_clock::time_point StartTime;
static bool StartTimeInitialized = false;

// Timer thread state
static std::thread TimerThread;
static std::atomic<bool> TimerRunning{false};
static std::atomic<unsigned> TimerIntervalMs{0};
static WinTimerClass *TimerInstance = nullptr;

static void TimerThreadFunc()
{
    while (TimerRunning.load()) {
        std::this_thread::sleep_for(std::chrono::milliseconds(TimerIntervalMs.load()));
        if (TimerRunning.load() && TimerInstance) {
            TimerInstance->Update_Tick_Count();
        }
    }
}

// TimerClass/CountDownTimerClass are mostly used by TD
// (RA has it's own impl)
TimerClass::TimerClass(BaseTimerEnum timer, bool start) : Accumulated(0), Started(0), TickType(timer)
{
	if(start && TimerSystemOn)
        Start();
}

long TimerClass::Set(long value, bool start)
{
	Started = 0;
	Accumulated = value;
	if(start)
        return Start();

	return Time();
}

long TimerClass::Start(void)
{
    if(!Started)
        Started = Get_Ticks() + 1;
    return Time();
}

long TimerClass::Time(void)
{
	if(Started)
    {
		long ticks = Get_Ticks();
		Accumulated += ticks - (Started-1);
		Started = ticks+1;
	}
	return Accumulated;
}

long TimerClass::Get_Ticks(void)
{
	if(WindowsTimer && TickType == BT_SYSTEM) // BT_USER seems unused
		return WindowsTimer->Get_System_Tick_Count();

	return 0;
}

CountDownTimerClass::CountDownTimerClass(BaseTimerEnum timer, long set, bool on) : TimerClass(timer, on)
{
	Set(set, on);
}

CountDownTimerClass::CountDownTimerClass(BaseTimerEnum timer, bool on) : TimerClass(timer, false), DelayTime(0)
{
	if(on)
        Start();
}

long CountDownTimerClass::Set(long value, bool start)
{
	DelayTime = value;
	TimerClass::Reset(start);
	return Time();
}

long CountDownTimerClass::Time(void)
{
	long ticks = DelayTime - TimerClass::Time();

	if(ticks < 0)
		ticks = 0;

	return ticks;
}

WinTimerClass::WinTimerClass(unsigned freq, bool partial) : SysTicks(0), UserTicks(0)
{
    (void)partial;

    // Initialize start time if not already done
    if (!StartTimeInitialized) {
        StartTime = std::chrono::steady_clock::now();
        StartTimeInitialized = true;
    }

    // Calculate interval in milliseconds
    TimerIntervalMs.store(1000 / freq);
    TimerInstance = this;
    TimerRunning.store(true);

    // Start timer thread
    TimerThread = std::thread(TimerThreadFunc);
    TimerHandle = 1;  // Non-zero to indicate timer is active

	TimerSystemOn = true;
}

WinTimerClass::~WinTimerClass()
{
    // Stop timer thread
    TimerRunning.store(false);
    if (TimerThread.joinable()) {
        TimerThread.join();
    }
    TimerInstance = nullptr;
    TimerHandle = 0;
	TimerSystemOn = false;
}

void WinTimerClass::Update_Tick_Count(void)
{
    SysTicks++;
    UserTicks++;
}

unsigned WinTimerClass::Get_System_Tick_Count(void)
{
    return SysTicks;
}

uint32_t Get_Time_Ms()
{
    // Initialize on first call if needed
    if (!StartTimeInitialized) {
        StartTime = std::chrono::steady_clock::now();
        StartTimeInitialized = true;
    }

    auto now = std::chrono::steady_clock::now();
    auto duration = std::chrono::duration_cast<std::chrono::milliseconds>(now - StartTime);
    return static_cast<uint32_t>(duration.count());
}
