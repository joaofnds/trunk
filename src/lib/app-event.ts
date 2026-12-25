import { listen } from "@tauri-apps/api/event";
import { onMount } from "svelte";
import type { EventPayloads } from "./event-payloads.js";

export interface AppEventSubscription {
	/** Settles once the listener is in place, or rejects when it cannot be. */
	readonly registered: Promise<void>;
	/** Ends delivery at once, and removes a listener still being registered. */
	stop(): void;
}

/** Puts a listener in place that calls `hear` with each payload, and returns
 *  what removes it. */
type Register<T> = (hear: (payload: T) => void) => Promise<() => void>;

function subscribe<T>(
	register: Register<T>,
	handle: (payload: T) => void,
): AppEventSubscription {
	let stopped = false;
	let unlisten: (() => void) | undefined;

	const registered = register((payload) => {
		if (!stopped) handle(payload);
	}).then((remove) => {
		if (stopped) remove();
		else unlisten = remove;
	});

	return {
		registered,
		stop() {
			stopped = true;
			unlisten?.();
		},
	};
}

function appEvent<Name extends keyof EventPayloads>(
	event: Name,
): Register<EventPayloads[Name]> {
	return (hear) =>
		listen<EventPayloads[Name]>(event, ({ payload }) => hear(payload));
}

/** Hands `handle` the payload of each `event` the app emits, until stopped. */
export function subscribeToAppEvent<Name extends keyof EventPayloads>(
	event: Name,
	handle: (payload: EventPayloads[Name]) => void,
): AppEventSubscription {
	return subscribe(appEvent(event), handle);
}

/**
 * Keeps the listener `register` puts in place for as long as the component
 * being initialised is mounted. `onunregistered` hears that it could not be.
 */
export function listenWhileMounted<T>(
	register: Register<T>,
	handle: (payload: T) => void,
	onunregistered: (error: unknown) => void,
): void {
	onMount(() => {
		const { registered, stop } = subscribe(register, handle);
		registered.catch(onunregistered);

		return stop;
	});
}

/** Subscribes to `event` for as long as the component being initialised is
 *  mounted. `onunregistered` hears that the listener could not be put in
 *  place. */
export function onAppEvent<Name extends keyof EventPayloads>(
	event: Name,
	handle: (payload: EventPayloads[Name]) => void,
	onunregistered: (error: unknown) => void = (error) =>
		console.error(`Listening for ${event} failed`, error),
): void {
	listenWhileMounted(appEvent(event), handle, onunregistered);
}
