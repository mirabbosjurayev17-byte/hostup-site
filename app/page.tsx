"use client";

import { useState } from "react";
import LoginForm from "@/components/LoginForm";
import Dashboard from "@/components/Dashboard";

export default function Home() {
  const [user, setUser] = useState<string | null>(null);

  if (!user) {
    return <LoginForm onSuccess={(u) => setUser(u)} />;
  }

  return <Dashboard username={user} onLogout={() => setUser(null)} />;
}
