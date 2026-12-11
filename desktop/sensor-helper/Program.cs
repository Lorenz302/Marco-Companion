using System;
using System.IO;
using System.Linq;
using System.Threading;
using LibreHardwareMonitor.Hardware;

namespace MarcoSensorHelper
{
    internal static class Program
    {
        private static bool IsPawnIoInstalled()
        {
            try
            {
                return Directory.Exists(@"C:\Program Files\PawnIO")
                    || File.Exists(@"C:\Windows\System32\drivers\PawnIO.sys");
            }
            catch
            {
                return false;
            }
        }

        private static float? ReadCpuTemp(Computer computer)
        {
            float? best = null;
            int bestPriority = 99;

            foreach (var hw in computer.Hardware)
            {
                if (hw.HardwareType != HardwareType.Cpu) continue;
                hw.Update();
                foreach (var sensor in hw.Sensors)
                {
                    if (sensor.SensorType != SensorType.Temperature || !sensor.Value.HasValue) continue;
                    float val = sensor.Value.Value;
                    if (val <= 1f || val >= 140f) continue;

                    string name = (sensor.Name ?? "").ToLowerInvariant();
                    int prio = 50;
                    if (name.Contains("tctl") || name.Contains("tdie")) prio = 1;
                    else if (name.Contains("package")) prio = 2;
                    else if (name.Contains("ccd1") || name.Contains("core average")) prio = 3;
                    else if (name.Contains("core max")) prio = 4;
                    else if (name.Contains("core")) prio = 10;

                    if (prio < bestPriority)
                    {
                        bestPriority = prio;
                        best = val;
                    }
                }
            }
            return best;
        }

        private static int Main()
        {
            Console.OutputEncoding = System.Text.Encoding.UTF8;
            Computer computer = null;
            bool opened = false;

            while (true)
            {
                try
                {
                    bool pawnIo = IsPawnIoInstalled();
                    if (!opened && pawnIo)
                    {
                        computer = new Computer
                        {
                            IsCpuEnabled = true,
                            IsGpuEnabled = false,
                            IsMemoryEnabled = false,
                            IsMotherboardEnabled = false,
                            IsControllerEnabled = false,
                            IsNetworkEnabled = false,
                            IsStorageEnabled = false
                        };
                        computer.Open();
                        opened = true;
                    }

                    int ctmp = 0;
                    if (opened && computer != null)
                    {
                        var t = ReadCpuTemp(computer);
                        if (t.HasValue)
                        {
                            ctmp = (int)Math.Round(t.Value);
                        }
                    }

                    Console.WriteLine("{\"ctmp\":" + ctmp + ",\"pawnio\":" + (pawnIo ? "true" : "false") + "}");
                    Console.Out.Flush();
                }
                catch (Exception ex)
                {
                    string safe = (ex.Message ?? "").Replace("\"", "'").Replace("\r", " ").Replace("\n", " ");
                    Console.WriteLine("{\"ctmp\":0,\"pawnio\":" + (IsPawnIoInstalled() ? "true" : "false") + ",\"err\":\"" + safe + "\"}");
                    Console.Out.Flush();
                    try { computer?.Close(); } catch { }
                    computer = null;
                    opened = false;
                }

                Thread.Sleep(1500);
            }
        }
    }
}
