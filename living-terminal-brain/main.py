import asyncio
import json
import psutil
import websockets
from enum import Enum

class Mood(str, Enum):
    CALM = "Calm"
    FOCUSED = "Focused"
    STRESSED = "Stressed"
    EXHAUSTED = "Exhausted"
    EUPHORIC = "Euphoric"
    PANIC = "Panic"

class Weather(str, Enum):
    CLEAR = "Clear"
    RAIN = "Rain"
    THUNDERSTORM = "Thunderstorm"
    FOG = "Fog"
    SUNRISE = "Sunrise"
    DEEP_SPACE = "Deep Space"

# Global State
current_mood = Mood.CALM
current_weather = Weather.CLEAR
heartbeat_bpm = 60
breathing_rate = 1.0 # Multiplier

async def metrics_loop():
    global current_mood, current_weather, heartbeat_bpm, breathing_rate
    while True:
        try:
            cpu_usage = psutil.cpu_percent(interval=1)
            mem_usage = psutil.virtual_memory().percent
            
            # Simple heuristic
            if cpu_usage > 80:
                current_mood = Mood.PANIC
                heartbeat_bpm = 140
                breathing_rate = 2.5
                current_weather = Weather.THUNDERSTORM
            elif cpu_usage > 50:
                current_mood = Mood.STRESSED
                heartbeat_bpm = 100
                breathing_rate = 1.5
                current_weather = Weather.RAIN
            else:
                current_mood = Mood.CALM
                heartbeat_bpm = 60
                breathing_rate = 1.0
                current_weather = Weather.CLEAR
            
        except Exception as e:
            print(f"Metrics loop error: {e}")
        finally:
            await asyncio.sleep(2)

async def websocket_handler(websocket):
    print("UI Connected")
    try:
        while True:
            net = psutil.net_io_counters()
            disk = psutil.disk_usage('/')
            # Send current state to UI
            state = {
                "mood": current_mood.value,
                "weather": current_weather.value,
                "heartbeat_bpm": heartbeat_bpm,
                "breathing_rate": breathing_rate,
                "cpu_usage": psutil.cpu_percent(),
                "mem_usage": psutil.virtual_memory().percent,
                "disk_usage": disk.percent,
                "net_sent": net.bytes_sent,
                "net_recv": net.bytes_recv,
                "procs": len(psutil.pids())
            }
            await websocket.send(json.dumps(state))
            
            # Non-blocking receive (e.g. typing speed)
            try:
                msg = await asyncio.wait_for(websocket.recv(), timeout=1.0)
                # Parse msg...
                print("Received from UI:", msg)
            except asyncio.TimeoutError:
                pass
                
    except websockets.exceptions.ConnectionClosed:
        print("UI Disconnected")

async def main():
    asyncio.create_task(metrics_loop())
    print("Starting Brain Server on ws://localhost:8765")
    async with websockets.serve(websocket_handler, "localhost", 8765):
        await asyncio.Future()  # run forever

if __name__ == "__main__":
    asyncio.run(main())
