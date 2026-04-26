"use client";

import { LogOut, Server } from "lucide-react";

export default function Header({
  username,
  onLogout,
}: {
  username: string;
  onLogout: () => void;
}) {
  return (
    <header className="bg-white border-b border-gray-200 sticky top-0 z-30">
      <div className="max-w-6xl mx-auto px-4 sm:px-6 h-16 flex items-center justify-between">
        <div className="flex items-center gap-2">
          <div className="bg-brand-accent rounded-md p-1.5">
            <Server className="text-white" size={18} />
          </div>
          <span className="text-lg font-bold tracking-tight text-brand">
            HOSTUP<span className="text-brand-accent">.COM</span>
          </span>
        </div>

        <div className="flex items-center gap-3">
          <span className="hidden sm:inline text-sm text-gray-600">
            Signed in as{" "}
            <span className="font-semibold text-gray-900">{username}</span>
          </span>
          <button
            onClick={onLogout}
            className="inline-flex items-center gap-1.5 text-sm font-medium text-gray-700 hover:text-white hover:bg-brand-accent border border-gray-300 hover:border-brand-accent rounded-lg px-3 py-1.5 transition-colors"
          >
            <LogOut size={15} />
            Logout
          </button>
        </div>
      </div>
    </header>
  );
}
