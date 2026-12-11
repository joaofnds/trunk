import { describe, expect, it } from "vitest";
import { loadedPreference } from "./loaded-preference.svelte.js";

/** Reads that each answer in turn, the way repeated reads of a store would. */
function reads<T>(...answers: (T | Error)[]) {
	let count = 0;
	return {
		read: (): Promise<T> => {
			const answer = answers[count++];
			if (answer instanceof Error) return Promise.reject(answer);

			return Promise.resolve(answer);
		},
		get count() {
			return count;
		},
	};
}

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

	it("replays a change made before the saved value is read over that value", async () => {
		const widths = loadedPreference({ sha: 80, author: 120 });
		const held = heldRead<{ sha: number; author: number }>();
		widths.load(held.read, () => {});

		widths.change((current) => ({ ...current, author: 140 }));
		held.answer({ sha: 100, author: 200 });
		await afterRead(held.settled);

		expect(widths.value).toEqual({ sha: 100, author: 140 });
	});

	it("saves its value through the write it is given", async () => {
		const zoom = loadedPreference(1);
		const writes: number[] = [];
		zoom.load(reads(1.3).read, () => {});
		zoom.choose(1.1);

		await zoom.save(
			async (level) => void writes.push(level),
			() => {},
		);

		expect(writes).toEqual([1.1]);
	});

	it("reads nothing again once the saved value was read", async () => {
		const zoom = loadedPreference(1);
		const store = reads(1.3);
		zoom.load(store.read, () => {});

		await zoom.save(
			async () => {},
			() => {},
		);

		expect(store.count).toBe(1);
	});

	it("reports a save its write could not make", async () => {
		const zoom = loadedPreference(1);
		const unsaved: string[] = [];
		zoom.load(reads(1.3).read, () => {});

		await zoom.save(
			() => Promise.reject(new Error("disk full")),
			() => unsaved.push("zoom"),
		);

		expect(unsaved).toEqual(["zoom"]);
	});

	describe("when its saved value could not be read", () => {
		it("reads it again to save, and saves the changes made since over it", async () => {
			const widths = loadedPreference({ sha: 80, author: 120 });
			const writes: { sha: number; author: number }[] = [];
			widths.load(
				reads(new Error("disk unreadable"), { sha: 100, author: 200 }).read,
				() => {},
			);
			widths.change((current) => ({ ...current, author: 140 }));

			await widths.save(
				async (value) => void writes.push(value),
				() => {},
			);

			expect(writes).toEqual([{ sha: 100, author: 140 }]);
		});

		it("saves nothing and reports the save when the second read fails too", async () => {
			const widths = loadedPreference({ sha: 80, author: 120 });
			const writes: unknown[] = [];
			const reported: string[] = [];
			widths.load(
				reads<{ sha: number; author: number }>(
					new Error("disk unreadable"),
					new Error("disk unreadable"),
				).read,
				() => reported.push("unread"),
			);

			await widths.save(
				async (value) => void writes.push(value),
				() => reported.push("unsaved"),
			);

			expect([writes, reported]).toEqual([[], ["unread", "unread", "unsaved"]]);
		});
	});
});
