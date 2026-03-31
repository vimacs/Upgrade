"use client";

import { useEffect, useRef, useCallback } from "react";

interface WsEvent {
  event: string;
  payload: Record<string, unknown>;
}

type EventHandler = (payload: Record<string, unknown>) => void;

const WS_BASE = process.env.NEXT_PUBLIC_WS_URL ?? "ws://localhost:8080/api/ws";

export function useWebSocket(onEvent: EventHandler) {
  const wsRef = useRef<WebSocket | null>(null);
  const onEventRef = useRef(onEvent);
  onEventRef.current = onEvent;

  const connect = useCallback(() => {
    const token = localStorage.getItem("token");
    if (!token) return;

    const ws = new WebSocket(`${WS_BASE}?token=${token}`);

    ws.onmessage = (e) => {
      try {
        const data: WsEvent = JSON.parse(e.data);
        onEventRef.current(data.payload);
      } catch {
        // ignore malformed messages
      }
    };

    ws.onclose = () => {
      // Reconnect after 3 seconds
      setTimeout(connect, 3000);
    };

    wsRef.current = ws;
  }, []);

  useEffect(() => {
    connect();
    return () => {
      wsRef.current?.close();
    };
  }, [connect]);
}
