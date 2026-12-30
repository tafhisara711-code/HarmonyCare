"use client";

import { useEffect, useState } from "react";
import { Button } from "./ui";

const initialSeconds = 5 * 60;

export function ApprovalClock() {
  const [remaining, setRemaining] = useState(initialSeconds);
  const [deadline, setDeadline] = useState<number | null>(null);
  useEffect(() => {
    if (deadline === null) return;
    const timer = window.setInterval(() => {
      const seconds = Math.max(0, Math.ceil((deadline - Date.now()) / 1000));
      setRemaining(seconds);
      if (seconds === 0) setDeadline(null);
    }, 1000);
    return () => window.clearInterval(timer);
  }, [deadline]);

  function toggle() {
    if (deadline !== null) {
      setRemaining(Math.max(0, Math.ceil((deadline - Date.now()) / 1000)));
      setDeadline(null);
    } else {
      const seconds = remaining || initialSeconds;
      setRemaining(seconds);
      setDeadline(Date.now() + seconds * 1000);
    }
  }
  const time = [Math.floor(remaining / 60), remaining % 60].map((n) => String(n).padStart(2, "0")).join(":");
  return <div className="clock-example">
    <span>Sample expiry <strong role="timer">{remaining ? time : "Expired"}</strong></span>
    <Button type="button" variant="ghost" onClick={toggle}>
      {deadline !== null ? "Pause countdown" : remaining === initialSeconds ? "Start countdown" : remaining ? "Resume countdown" : "Replay countdown"}
    </Button>
  </div>;
}
