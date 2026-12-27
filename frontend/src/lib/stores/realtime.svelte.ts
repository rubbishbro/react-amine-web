import { issueDmWsTicket, type DmMessageOut } from '$lib/api/client';
import { notificationsStore } from '$lib/stores/notifications.svelte';

export type WsStatus = 'disconnected' | 'connecting' | 'connected';

export type DmReadEvent = {
	reader_id: number;
	message_ids: number[];
};

export type RealtimeHandlers = {
	onMessage?: (msg: DmMessageOut) => void;
	onRecall?: (msg: DmMessageOut) => void;
	onRead?: (ev: DmReadEvent) => void;
};

let status = $state<WsStatus>('disconnected');
let onlineIds = $state<number[]>([]);
let lastSeenMap = $state<Record<number, string>>({});
let typingPeers = $state<Record<number, boolean>>({});

let activeUserId: number | null = null;
let desiredRunning = false;
let socket: WebSocket | null = null;
let pingTimer: ReturnType<typeof setInterval> | null = null;
let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
let reconnectDelay = 3000;
let connectionEpoch = 0;

const listeners = new Set<RealtimeHandlers>();
const typingTimers = new Map<number, ReturnType<typeof setTimeout>>();
const lastTypingSentAt = new Map<number, number>();

function clearTimers() {
	if (pingTimer) {
		clearInterval(pingTimer);
		pingTimer = null;
	}
	if (reconnectTimer) {
		clearTimeout(reconnectTimer);
		reconnectTimer = null;
	}
}

function setUserOnline(userId: number, online: boolean, lastSeen?: string | null) {
	if (online) {
		if (!onlineIds.includes(userId)) {
			onlineIds = [...onlineIds, userId];
		}
		if (lastSeenMap[userId]) {
			const next = { ...lastSeenMap };
			delete next[userId];
			lastSeenMap = next;
		}
	} else {
		if (onlineIds.includes(userId)) {
			onlineIds = onlineIds.filter((id) => id !== userId);
		}
		if (lastSeen) {
			lastSeenMap = { ...lastSeenMap, [userId]: lastSeen };
		}
	}
}

function markPeerTyping(senderId: number) {
	typingPeers = { ...typingPeers, [senderId]: true };
	const existing = typingTimers.get(senderId);
	if (existing) clearTimeout(existing);
	typingTimers.set(
		senderId,
		setTimeout(() => {
			typingTimers.delete(senderId);
			const next = { ...typingPeers };
			delete next[senderId];
			typingPeers = next;
		}, 3500)
	);
}

async function openSocket(uid: number, epoch: number) {
	if (typeof window === 'undefined' || epoch !== connectionEpoch || activeUserId !== uid) return;
	status = 'connecting';
	try {
		const { ticket } = await issueDmWsTicket();
		if (epoch !== connectionEpoch || activeUserId !== uid) return;
		const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
		const wsUrl = `${proto}//${window.location.host}/api/v1/dm/ws/${uid}?ticket=${encodeURIComponent(ticket)}`;
		const ws = new WebSocket(wsUrl);
		socket = ws;

		ws.onopen = () => {
			if (epoch !== connectionEpoch) {
				ws.close();
				return;
			}
			status = 'connected';
			reconnectDelay = 3000;
			setUserOnline(uid, true);
			pingTimer = setInterval(() => {
				if (ws.readyState === WebSocket.OPEN) {
					ws.send(JSON.stringify({ event: 'ping' }));
				}
			}, 25_000);
		};

		ws.onmessage = (ev) => {
			if (epoch !== connectionEpoch) return;
			try {
				const parsed = JSON.parse(String(ev.data)) as {
					event?: string;
					data?: Record<string, unknown>;
				};
				const event = parsed.event;
				const data = parsed.data;
				if (!event || !data) return;

				if (event === 'presence_snapshot' && Array.isArray(data.online_user_ids)) {
					onlineIds = data.online_user_ids.filter((x): x is number => typeof x === 'number');
				} else if (event === 'presence_change' && typeof data.user_id === 'number') {
					setUserOnline(
						data.user_id,
						Boolean(data.online),
						typeof data.last_seen === 'string' ? data.last_seen : null
					);
				} else if (event === 'typing' && typeof data.sender_id === 'number') {
					markPeerTyping(data.sender_id);
				} else if (event === 'new_message') {
					const msg = data as unknown as DmMessageOut;
					// Clear typing bubble immediately when their message arrives
					if (typingPeers[msg.sender_id]) {
						const next = { ...typingPeers };
						delete next[msg.sender_id];
						typingPeers = next;
					}
					for (const h of listeners) h.onMessage?.(msg);
					void notificationsStore.refreshCounts(true);
				} else if (event === 'message_recalled') {
					const msg = data as unknown as DmMessageOut;
					for (const h of listeners) h.onRecall?.(msg);
				} else if (event === 'messages_read' && typeof data.reader_id === 'number') {
					const readEv: DmReadEvent = {
						reader_id: data.reader_id,
						message_ids: Array.isArray(data.message_ids)
							? data.message_ids.filter((x): x is number => typeof x === 'number')
							: []
					};
					for (const h of listeners) h.onRead?.(readEv);
				}
			} catch {
				// ignore malformed frames
			}
		};

		ws.onclose = () => {
			if (socket === ws) socket = null;
			clearTimers();
			if (epoch !== connectionEpoch || activeUserId !== uid) {
				status = 'disconnected';
				return;
			}
			status = 'disconnected';
			const delay = reconnectDelay;
			reconnectDelay = Math.min(reconnectDelay * 1.5, 12_000);
			reconnectTimer = setTimeout(() => void openSocket(uid, epoch), delay);
		};
	} catch {
		if (epoch !== connectionEpoch || activeUserId !== uid) return;
		status = 'disconnected';
		const delay = reconnectDelay;
		reconnectDelay = Math.min(reconnectDelay * 1.5, 12_000);
		reconnectTimer = setTimeout(() => void openSocket(uid, epoch), delay);
	}
}

export const realtime = {
	get status() {
		return status;
	},
	get onlineIds() {
		return onlineIds;
	},
	get onlineCount() {
		return onlineIds.length;
	},

	isOnline(userId: number | null | undefined): boolean {
		return typeof userId === 'number' && onlineIds.includes(userId);
	},

	lastSeen(userId: number | null | undefined): string | null {
		return typeof userId === 'number' ? (lastSeenMap[userId] ?? null) : null;
	},

	isTyping(userId: number | null | undefined): boolean {
		return typeof userId === 'number' && Boolean(typingPeers[userId]);
	},

	seedPresence(ids: number[]) {
		if (status === 'connected') return;
		onlineIds = [...ids];
	},

	connect(userId: number) {
		if (activeUserId === userId && desiredRunning) return;
		this.disconnect();
		activeUserId = userId;
		desiredRunning = true;
		reconnectDelay = 3000;
		const epoch = ++connectionEpoch;
		void openSocket(userId, epoch);
	},

	disconnect() {
		connectionEpoch++;
		activeUserId = null;
		desiredRunning = false;
		clearTimers();
		if (socket) {
			const ws = socket;
			socket = null;
			ws.close();
		}
		status = 'disconnected';
		typingPeers = {};
		for (const t of typingTimers.values()) clearTimeout(t);
		typingTimers.clear();
	},

	sendTyping(receiverId: number) {
		if (!socket || socket.readyState !== WebSocket.OPEN) return;
		const now = Date.now();
		const last = lastTypingSentAt.get(receiverId) ?? 0;
		if (now - last < 2000) return;
		lastTypingSentAt.set(receiverId, now);
		socket.send(JSON.stringify({ event: 'typing', receiver_id: receiverId }));
	},

	subscribe(handlers: RealtimeHandlers): () => void {
		listeners.add(handlers);
		return () => {
			listeners.delete(handlers);
		};
	}
};
