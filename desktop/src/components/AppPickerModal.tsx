import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AppWindow, FolderOpen, Search, X } from "lucide-react";
import type { InstalledApp } from "../types";

interface AppPickerModalProps {
  onSelect: (name: string, path: string) => void;
  onClose: () => void;
}

export function AppPickerModal({ onSelect, onClose }: AppPickerModalProps) {
  const [apps, setApps] = useState<InstalledApp[]>([]);
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    invoke<InstalledApp[]>("list_installed_apps")
      .then(setApps)
      .catch(console.error)
      .finally(() => setLoading(false));
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return apps;
    return apps.filter((a) => a.name.toLowerCase().includes(q));
  }, [apps, query]);

  const handleBrowse = async () => {
    const path = await invoke<string | null>("browse_app_file");
    if (path) {
      const file = path.split(/[\\/]/).pop() || path;
      const cleanName = file.replace(/\.(exe|lnk|bat|cmd)$/i, "");
      onSelect(cleanName, path);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-xs p-4">
      <div className="w-full max-w-lg rounded-2xl border border-zinc-800 bg-zinc-900 shadow-2xl overflow-hidden flex flex-col max-h-[82vh]">
        <div className="flex items-center justify-between px-5 py-4 border-b border-zinc-800">
          <div className="flex items-center gap-2.5">
            <AppWindow className="w-5 h-5 text-sky-400" />
            <h2 className="text-base font-semibold text-zinc-100">Pick an App</h2>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-zinc-400 hover:text-zinc-100 hover:bg-zinc-800 transition-colors cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Search + Browse .exe */}
        <div className="p-4 border-b border-zinc-800 flex items-center gap-2">
          <div className="flex-1 flex items-center gap-2 px-3 py-2 rounded-xl border border-zinc-800 bg-zinc-950 focus-within:border-sky-500">
            <Search className="w-4 h-4 text-zinc-500" />
            <input
              autoFocus
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search installed apps (Discord, Steam, Spotify, FFTP...)"
              className="flex-1 bg-transparent text-xs text-zinc-100 placeholder-zinc-500 focus:outline-none"
            />
          </div>
          <button
            onClick={handleBrowse}
            className="flex items-center gap-1.5 px-3 py-2 rounded-xl border border-zinc-700 bg-zinc-950 hover:border-sky-500 text-xs font-medium text-zinc-200 hover:text-sky-300 transition-colors cursor-pointer shrink-0"
          >
            <FolderOpen className="w-4 h-4" />
            Browse .exe
          </button>
        </div>

        {/* App List */}
        <div className="flex-1 overflow-y-auto p-3 space-y-1">
          {loading ? (
            <div className="text-center py-8 text-xs text-zinc-500">Scanning Windows Start Menu...</div>
          ) : filtered.length === 0 ? (
            <div className="text-center py-8 text-xs text-zinc-500">
              No matching apps found. Click <strong>Browse .exe</strong> to pick any file!
            </div>
          ) : (
            filtered.map((app) => (
              <button
                key={`${app.name}-${app.path}`}
                onClick={() => onSelect(app.name, app.path)}
                className="w-full flex items-center justify-between px-3 py-2.5 rounded-xl hover:bg-sky-500/15 border border-transparent hover:border-sky-500/30 text-left transition-colors cursor-pointer group"
              >
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-zinc-100 group-hover:text-sky-300 truncate">
                    {app.name}
                  </div>
                  <div className="text-[11px] text-zinc-500 truncate font-mono">{app.path}</div>
                </div>
                <span className="text-[11px] font-medium text-sky-400 opacity-0 group-hover:opacity-100 ml-2 shrink-0">
                  Select
                </span>
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
