"use client";

import {
  Globe,
  Server,
  CheckCircle2,
  Calendar,
  Shield,
  Settings,
  Wifi,
  Lock,
  Activity,
  ArrowRight,
} from "lucide-react";
import Header from "./Header";

export default function Dashboard({
  username,
  onLogout,
}: {
  username: string;
  onLogout: () => void;
}) {
  return (
    <div className="min-h-screen bg-[#f5f7fb]">
      <Header username={username} onLogout={onLogout} />

      {/* Hero */}
      <section className="relative bg-[#10163A] text-white overflow-hidden">
        <div className="absolute inset-0 opacity-[0.07] pointer-events-none">
          <div className="absolute -top-24 -right-24 w-96 h-96 rounded-full bg-brand-accent blur-3xl" />
          <div className="absolute -bottom-24 -left-24 w-96 h-96 rounded-full bg-blue-400 blur-3xl" />
        </div>

        <div className="relative max-w-6xl mx-auto px-4 sm:px-6 pt-14 pb-28">
          <p className="text-xs uppercase tracking-[0.2em] text-white/60 mb-3">
            Client Dashboard
          </p>
          <h1 className="text-3xl sm:text-4xl font-bold tracking-tight">
            Your Active Services
          </h1>
          <p className="mt-3 text-white/70 max-w-xl">
            Welcome back, {username}. Here&apos;s an overview of all the products
            and subscriptions currently active on your HOSTUP.COM account.
          </p>
        </div>

        {/* Wave divider */}
        <div className="absolute bottom-0 left-0 right-0 leading-[0]">
          <svg
            xmlns="http://www.w3.org/2000/svg"
            viewBox="0 0 1440 120"
            className="w-full h-[80px]"
            preserveAspectRatio="none"
          >
            <path
              fill="#f5f7fb"
              d="M0,64L80,69.3C160,75,320,85,480,80C640,75,800,53,960,53.3C1120,53,1280,75,1360,85.3L1440,96L1440,120L1360,120C1280,120,1120,120,960,120C800,120,640,120,480,120C320,120,160,120,80,120L0,120Z"
            />
          </svg>
        </div>
      </section>

      {/* Cards */}
      <main className="max-w-6xl mx-auto px-4 sm:px-6 -mt-12 relative z-10 pb-16">
        <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
          {/* CARD 1: DOMAIN */}
          <article className="bg-white rounded-2xl border border-gray-200 shadow-sm hover:shadow-md transition-shadow overflow-hidden flex flex-col">
            <div className="p-6 pb-5 border-b border-gray-100">
              <div className="flex items-start justify-between">
                <div className="flex items-center gap-3">
                  <div className="w-12 h-12 rounded-xl bg-blue-50 text-blue-600 flex items-center justify-center">
                    <Globe size={24} />
                  </div>
                  <div>
                    <p className="text-xs uppercase tracking-wider text-gray-500 font-medium">
                      Domain Name
                    </p>
                    <h3 className="text-lg font-bold text-gray-900">
                      www.sofiamebel.uz
                    </h3>
                  </div>
                </div>
                <span className="inline-flex items-center gap-1 bg-green-50 text-green-700 text-xs font-semibold px-2.5 py-1 rounded-full border border-green-200">
                  <CheckCircle2 size={12} />
                  Active
                </span>
              </div>
            </div>

            <div className="p-6 space-y-4 flex-1">
              <ul className="space-y-2.5 text-sm text-gray-700">
                <li className="flex items-center gap-2">
                  <Shield size={16} className="text-green-600" />
                  Domain Privacy included
                </li>
                <li className="flex items-center gap-2">
                  <Settings size={16} className="text-green-600" />
                  DNS Management
                </li>
              </ul>

              <div className="flex items-center gap-2 text-sm text-gray-600 bg-gray-50 rounded-lg px-3 py-2.5">
                <Calendar size={15} className="text-gray-400" />
                <span>
                  <span className="font-medium text-gray-800">17 Apr 2025</span>{" "}
                  →{" "}
                  <span className="font-medium text-gray-800">16 Apr 2026</span>
                </span>
              </div>
            </div>

            <div className="px-6 pb-6">
              <button className="w-full inline-flex items-center justify-center gap-2 bg-brand text-white hover:bg-brand-dark transition-colors font-semibold py-2.5 rounded-lg">
                Manage Domain
                <ArrowRight size={16} />
              </button>
            </div>
          </article>

          {/* CARD 2: HOSTING */}
          <article className="bg-white rounded-2xl border border-gray-200 shadow-sm hover:shadow-md transition-shadow overflow-hidden flex flex-col">
            <div className="p-6 pb-5 border-b border-gray-100">
              <div className="flex items-start justify-between">
                <div className="flex items-center gap-3">
                  <div className="w-12 h-12 rounded-xl bg-orange-50 text-brand-accent flex items-center justify-center">
                    <Server size={24} />
                  </div>
                  <div>
                    <p className="text-xs uppercase tracking-wider text-gray-500 font-medium">
                      Premium Hosting
                    </p>
                    <h3 className="text-lg font-bold text-gray-900">
                      $149{" "}
                      <span className="text-sm font-medium text-gray-500">
                        / 1 Year
                      </span>
                    </h3>
                  </div>
                </div>
                <span className="inline-flex items-center gap-1 bg-green-50 text-green-700 text-xs font-semibold px-2.5 py-1 rounded-full border border-green-200">
                  <CheckCircle2 size={12} />
                  Active
                </span>
              </div>
            </div>

            <div className="p-6 space-y-4 flex-1">
              <ul className="space-y-2.5 text-sm text-gray-700">
                <li className="flex items-center gap-2">
                  <Wifi size={16} className="text-green-600" />
                  Unlimited Bandwidth
                </li>
                <li className="flex items-center gap-2">
                  <Lock size={16} className="text-green-600" />
                  Free SSL Certificate
                </li>
                <li className="flex items-center gap-2">
                  <Activity size={16} className="text-green-600" />
                  100% Uptime Guarantee
                </li>
              </ul>

              <div className="flex items-center gap-2 text-sm text-gray-600 bg-gray-50 rounded-lg px-3 py-2.5">
                <Calendar size={15} className="text-gray-400" />
                <span>
                  <span className="font-medium text-gray-800">17 Apr 2025</span>{" "}
                  →{" "}
                  <span className="font-medium text-gray-800">16 Apr 2026</span>
                </span>
              </div>
            </div>

            <div className="px-6 pb-6">
              <button className="w-full inline-flex items-center justify-center gap-2 bg-brand-accent text-white hover:bg-orange-600 transition-colors font-semibold py-2.5 rounded-lg">
                Access cPanel
                <ArrowRight size={16} />
              </button>
            </div>
          </article>
        </div>

        <p className="text-center text-xs text-gray-500 mt-10">
          Need help? Contact our 24/7 support team via your HOSTUP.COM account.
        </p>
      </main>
    </div>
  );
}
