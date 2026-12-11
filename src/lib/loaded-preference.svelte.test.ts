import { describe, expect, it } from "vitest";
import { loadedPreference } from "./loaded-preference.svelte.js";

/** A read the test answers when it chooses to. */
function heldRead<T>() {
	let answer!: (value: T) => void;
	let fail!: (error: Error) => void;
	const read = new Promise<T>((resolve, reject) => {
		answer = resolve;
		fail = reject;
	});
	return { read: () => read, answer, fail, settled: read.catch(() => {}) };
}

/** Lets the read's handlers run after it settles. */
async function afterRead(settled: Promise<unknown>): Promise<void> {
	await settled;
	await Promise.resolve();
}

describe("loadedPreference", () => {
	it("shows its initial value until the saved one is read, then the saved one", async () => {
		const zoom = loadedPreference(1);
		const held = heldRead<number>();
		zoom.load(held.read, () => {});
		const beforeRead = zoom.value;

		held.answer(1.3);
		await afterRead(held.settled);

		expect([beforeRead, zoom.value]).toEqual([1, 1.3]);
	});

	it("keeps a value chosen before the saved one is read", async () => {
		const zoom = loadedPreference(1);
		const held = heldRead<number>();
		zoom.load(held.read, () => {});

		zoom.choose(1.1);
		held.answer(1.3);
		await afterRead(held.settled);

		expect(zoom.value).toBe(1.1);
	});

	it("keeps its initial value and reports a saved value it could not read", async () => {
		const zoom = loadedPreference(1);
		const held = heldRead<number>();
		const unread: string[] = [];
		zoom.load(held.read, () => unread.push("zoom"));

		held.fail(new Error("disk unreadable"));
		await afterRead(held.settled);

		expect([zoom.value, unread]).toEqual([1, ["zoom"]]);
	});
});
