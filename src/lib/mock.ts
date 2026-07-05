import type { TaskEvent, TaskId } from "../types";

/**
 * Demo event streams used when the frontend runs outside of Tauri
 * (plain `bun run dev` in a browser). Lets you develop and screenshot
 * the dashboard without a Windows machine.
 */
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const SCRIPTS: Record<TaskId, TaskEvent[]> = {
  store: [
    { type: "phase", name: "Triggering Store update scan" },
    { type: "line", text: "Get-CimInstance MDM_EnterpriseModernAppManagement_AppManagement01" },
    { type: "line", text: "Invoke-CimMethod -MethodName UpdateScanMethod" },
    { type: "line", text: "#RETURN|0" },
    { type: "done", exitCode: 0, summary: "Store update scan triggered — apps update in the background" },
  ],
  winget: [
    { type: "phase", name: "Scanning" },
    { type: "line", text: "Name              Id                Version   Available  Source" },
    { type: "line", text: "-----------------------------------------------------------------" },
    { type: "itemFound", name: "7-Zip", id: "7zip.7zip", currentVersion: "23.01", newVersion: "24.09" },
    { type: "itemFound", name: "Vivaldi", id: "Vivaldi.Vivaldi", currentVersion: "6.5", newVersion: "7.1" },
    { type: "itemFound", name: "PowerToys", id: "Microsoft.PowerToys", currentVersion: "0.84", newVersion: "0.87" },
    { type: "progress", detail: "3 packages to upgrade" },
    { type: "phase", name: "Downloading" },
    { type: "progress", item: "7-Zip", percent: 24 },
    { type: "progress", item: "7-Zip", percent: 61 },
    { type: "progress", item: "7-Zip", percent: 100 },
    { type: "phase", name: "Installing" },
    { type: "line", text: "Successfully installed 7-Zip" },
    { type: "progress", item: "Vivaldi", percent: 37 },
    { type: "progress", item: "Vivaldi", percent: 82 },
    { type: "progress", item: "Vivaldi", percent: 100 },
    { type: "line", text: "Successfully installed Vivaldi" },
    { type: "progress", item: "PowerToys", percent: 45 },
    { type: "progress", item: "PowerToys", percent: 100 },
    { type: "line", text: "Successfully installed PowerToys" },
    { type: "done", exitCode: 0, summary: "3 packages upgraded" },
  ],
  windowsUpdate: [
    { type: "phase", name: "Scanning for recommended updates" },
    { type: "itemFound", name: "2026-06 Cumulative Update for Windows 11 (KB5039212)" },
    { type: "itemFound", name: "Security Intelligence Update for Microsoft Defender" },
    { type: "line", text: "#COUNT|2" },
    { type: "phase", name: "Triggered Windows Update scan" },
    { type: "done", exitCode: 0, summary: "2 recommended updates found — Windows Update scan started" },
  ],
};

export async function runMockTask(
  id: TaskId,
  onEvent: (e: TaskEvent) => void,
): Promise<void> {
  for (const event of SCRIPTS[id]) {
    await sleep(event.type === "progress" ? 350 : 550);
    onEvent(event);
  }
}
