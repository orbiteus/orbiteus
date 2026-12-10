import { useQueryClient, type QueryClient } from "@tanstack/react-query";
import { useEffect, useRef } from "react";

/** Chapter 23: debounce refetches to ≥ 2 s per query key. */
export const REALTIME_DEBOUNCE_MS = 2_000;

const WORKPLACE_TOPICS = "object:*,agent-run:*";

const KERNEL_QUERY: Record<string, readonly (readonly string[])[]> = {
  "kernel.user": [["kernel", "user"]],
  "kernel.webhook": [["admin", "webhooks"]],
  "kernel.agent": [
    ["admin", "agents"],
    ["my", "agents"],
    ["agents"],
  ],
  "kernel.agent_run": [
    ["admin", "agent-runs"],
    ["agent-runs"],
  ],
  "kernel.attachment": [["admin", "attachments"]],
  "kernel.mail": [["admin", "mail"]],
  "kernel.connector": [["admin", "connectors"]],
  "kernel.module": [["admin", "modules"]],
  "kernel.setting": [["admin", "settings"]],
  "kernel.eval_suite": [["admin", "evals"]],
  "kernel.share_link": [["share-links"], ["portal"]],
};

export type ObjectEvent = {
  object?: string;
  id?: string;
  op?: string;
  at?: string;
};

/** TanStack keys to invalidate for an SSE object envelope. Never includes field values. */
export function queryKeysForObject(object: string): string[][] {
  const keys: string[][] = [["admin", "audit"]];
  const mapped = KERNEL_QUERY[object];
  if (mapped) {
    for (const key of mapped) {
      keys.push([...key]);
    }
    return keys;
  }
  const dot = object.indexOf(".");
  if (dot > 0) {
    keys.push([object.slice(0, dot), object.slice(dot + 1)]);
  }
  if (object.startsWith("knowledge.")) {
    keys.push(["knowledge"]);
  }
  return keys;
}

export function applyObjectEvent(
  qc: QueryClient,
  object: string,
  lastAt: Map<string, number>,
  now = Date.now(),
  debounceMs = REALTIME_DEBOUNCE_MS,
): boolean {
  const prev = lastAt.get(object);
  if (prev !== undefined && now - prev < debounceMs) {
    return false;
  }
  lastAt.set(object, now);
  for (const key of queryKeysForObject(object)) {
    void qc.invalidateQueries({ queryKey: key });
  }
  return true;
}

function sseUrl(): string {
  return `/api/v2/realtime/sse?topics=${encodeURIComponent(WORKPLACE_TOPICS)}`;
}

/**
 * One EventSource for the signed-in shell. Object writes refetch lists;
 * a dropped stream (kernel restart) refetches everything on reconnect.
 */
export function useWorkplaceRealtime(enabled: boolean): void {
  const qc = useQueryClient();
  const lastAt = useRef(new Map<string, number>());

  useEffect(() => {
    if (!enabled) return;
    if (typeof EventSource === "undefined") return;

    let es: EventSource | null = null;
    let opened = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let stopped = false;

    const onObject = (ev: Event) => {
      const msg = ev as MessageEvent<string>;
      let data: ObjectEvent = {};
      try {
        data = JSON.parse(msg.data) as ObjectEvent;
      } catch {
        return;
      }
      if (typeof data.object === "string") {
        applyObjectEvent(qc, data.object, lastAt.current);
      }
    };

    const onAgent = () => {
      applyObjectEvent(qc, "kernel.agent_run", lastAt.current);
    };

    const connect = () => {
      if (stopped) return;
      es = new EventSource(sseUrl(), { withCredentials: true });
      es.addEventListener("object.created", onObject);
      es.addEventListener("object.updated", onObject);
      es.addEventListener("object.deleted", onObject);
      es.addEventListener("agent-run.updated", onAgent);
      es.onopen = () => {
        if (opened) {
          void qc.invalidateQueries();
        }
        opened = true;
      };
      es.onerror = () => {
        es?.close();
        es = null;
        if (stopped) return;
        timer = setTimeout(connect, 3_000);
      };
    };

    connect();
    return () => {
      stopped = true;
      if (timer) clearTimeout(timer);
      es?.close();
    };
  }, [enabled, qc]);
}
