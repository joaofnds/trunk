import { describe, expect, it } from "vitest";
import { aParticipant } from "../../__tests__/helpers/updates/a-participant.js";
import { FakeUpdateHost } from "../../__tests__/helpers/updates/fake-update-host.js";
import { UpdatePreparation } from "./updates-lifecycle.js";

describe(UpdatePreparation, () => {
	it("flushes the captured drafts with the permit before installing the accepted version", async () => {
		const host = new FakeUpdateHost();
		const preparation = new UpdatePreparation(host);
		preparation.register(
			aParticipant(async (token) => {
				host.calls.push(`flush:${token}`);
			}),
		);

		await preparation.install("2.0.0");

		expect(host.calls).toEqual([
			"prepare:2.0.0",
			"drained:permit",
			"flush:permit",
			"install:2.0.0:permit",
		]);
		expect(host.frozen).toBe(true);
	});

	it("ends a restart cancelled while earlier work runs without preparing it", async () => {
		const host = new FakeUpdateHost();
		const work = Promise.withResolvers<void>();
		host.settle = () => work.promise;
		const preparation = new UpdatePreparation(host);

		const restart = preparation.install("2.0.0");
		preparation.cancel();
		await restart;

		expect(host.calls).toEqual([]);
		expect(host.frozen).toBe(false);
	});

	it("offers to cancel while earlier work runs", async () => {
		const host = new FakeUpdateHost();
		const work = Promise.withResolvers<void>();
		host.settle = () => work.promise;
		const preparation = new UpdatePreparation(host);

		const restart = preparation.install("2.0.0");
		const waiting = host.cancellable;
		work.resolve();
		await restart;

		expect(waiting).toBe(true);
		expect(host.cancellable).toBe(false);
	});

	it("flushes no draft until the backend's earlier work has settled", async () => {
		const host = new FakeUpdateHost();
		const drained = Promise.withResolvers<void>();
		const entered = Promise.withResolvers<void>();
		host.drained = async (token) => {
			host.calls.push(`drained:${token}`);
			entered.resolve();
			await drained.promise;
			host.calls.push("earlier-work-settled");
		};
		const preparation = new UpdatePreparation(host);
		preparation.register(
			aParticipant(async (token) => {
				host.calls.push(`flush:${token}`);
			}),
		);

		const restart = preparation.install("2.0.0");
		await entered.promise;
		drained.resolve();
		await restart;

		expect(host.calls).toEqual([
			"prepare:2.0.0",
			"drained:permit",
			"earlier-work-settled",
			"flush:permit",
			"install:2.0.0:permit",
		]);
	});

	it("ends a restart cancelled while the backend drains without saving a draft", async () => {
		const host = new FakeUpdateHost();
		const drained = Promise.withResolvers<void>();
		const entered = Promise.withResolvers<void>();
		host.drained = async (token) => {
			host.calls.push(`drained:${token}`);
			entered.resolve();
			await drained.promise;
		};
		const preparation = new UpdatePreparation(host);
		preparation.register(
			aParticipant(async (token) => {
				host.calls.push(`flush:${token}`);
			}),
		);

		const restart = preparation.install("2.0.0");
		await entered.promise;
		const waiting = host.cancellable;
		preparation.cancel();
		drained.resolve();
		await restart;

		expect(waiting).toBe(true);
		expect(host.calls).toEqual([
			"prepare:2.0.0",
			"drained:permit",
			"abort:permit",
		]);
		expect(host.frozen).toBe(false);
		expect(host.cancellable).toBe(false);
	});

	it("reopens Trunk when the backend drain fails", async () => {
		const host = new FakeUpdateHost();
		host.drained = async () => {
			throw new Error("exiting");
		};
		const preparation = new UpdatePreparation(host);

		await expect(preparation.install("2.0.0")).rejects.toThrow("exiting");

		expect(host.calls).toEqual(["prepare:2.0.0", "abort:permit"]);
		expect(host.frozen).toBe(false);
	});

	it("refuses a blocked editor at the click, before waiting on earlier work", async () => {
		const host = new FakeUpdateHost();
		host.settle = async () => {
			host.calls.push("settle");
		};
		const preparation = new UpdatePreparation(host);
		preparation.register({
			capture: () => ({
				generation: "1",
				blocker: "Finish the merge editor",
				flush: async () => {},
			}),
		});

		await expect(preparation.install("2.0.0")).rejects.toThrow(
			"Finish the merge editor",
		);

		expect(host.calls).toEqual([]);
	});

	it("defers before closing backend admission when an editor cannot be recovered", async () => {
		const host = new FakeUpdateHost();
		const preparation = new UpdatePreparation(host);
		preparation.register({
			capture: () => ({
				generation: "1",
				blocker: "Finish the merge editor",
				flush: async () => {},
			}),
		});

		await expect(preparation.install("2.0.0")).rejects.toThrow(
			"Finish the merge editor",
		);

		expect(host.calls).toEqual([]);
		expect(host.frozen).toBe(false);
	});

	it("awaits every flush before aborting after a failed save", async () => {
		const host = new FakeUpdateHost();
		const preparation = new UpdatePreparation(host);
		const held = Promise.withResolvers<void>();
		const entered = Promise.withResolvers<void>();
		preparation.register(
			aParticipant(async () => {
				throw new Error("disk full");
			}),
		);
		preparation.register(
			aParticipant(async () => {
				entered.resolve();
				await held.promise;
				host.calls.push("second-saved");
			}),
		);

		const result = preparation.install("2.0.0");
		const rejected = expect(result).rejects.toThrow("disk full");
		await entered.promise;
		expect(host.calls).toEqual(["prepare:2.0.0", "drained:permit"]);
		expect(host.frozen).toBe(true);
		held.resolve();
		await rejected;

		expect(host.calls).toEqual([
			"prepare:2.0.0",
			"drained:permit",
			"second-saved",
			"abort:permit",
		]);
		expect(host.frozen).toBe(false);
	});

	it("aborts when a draft changes during its acknowledged flush", async () => {
		const host = new FakeUpdateHost();
		const preparation = new UpdatePreparation(host);
		let generation = "1";
		preparation.register(
			aParticipant(
				async () => {
					generation = "2";
				},
				() => generation,
			),
		);

		await expect(preparation.install("2.0.0")).rejects.toThrow("changed");

		expect(host.calls).toEqual([
			"prepare:2.0.0",
			"drained:permit",
			"abort:permit",
		]);
	});

	describe("update recovery admission", () => {
		it.each([
			{
				outcome: "rejects",
				discard: (error: Error): Promise<void> => Promise.reject(error),
			},
			{
				outcome: "throws",
				discard: (error: Error): Promise<void> => {
					throw error;
				},
			},
		])(
			"reports retained snapshots when cleanup $outcome while leaving controls usable",
			async ({ discard }) => {
				const host = new FakeUpdateHost();
				const preparation = new UpdatePreparation(host);
				const original = new Error("save refused");
				const cleanup = new Error("snapshot disk unavailable");
				const entered = Promise.withResolvers<void>();
				const held = Promise.withResolvers<void>();
				preparation.register({
					capture: () => ({
						generation: "1",
						blocker: null,
						flush: async () => {
							throw original;
						},
						discard: () => discard(cleanup),
					}),
				});
				preparation.register({
					capture: () => ({
						generation: "1",
						blocker: null,
						flush: async () => {},
						discard: async () => {
							entered.resolve();
							await held.promise;
						},
					}),
				});

				const result = preparation.install("2.0.0");
				const error = result.catch((reason: unknown) => reason);
				await entered.promise;
				expect(host.frozen).toBe(false);
				held.resolve();

				expect(await error).toBeInstanceOf(AggregateError);
				expect(await error).toMatchObject({ errors: [original, cleanup] });
				expect(host.calls).toEqual([
					"prepare:2.0.0",
					"drained:permit",
					"abort:permit",
				]);
			},
		);
		it("keeps controls frozen when the backend cannot reopen admission", async () => {
			const host = new FakeUpdateHost();
			host.install = async () => {
				throw new Error("replacement failed");
			};
			host.abort = async () => {
				throw new Error("manual recovery required");
			};
			const preparation = new UpdatePreparation(host);

			await expect(preparation.install("2.0.0")).rejects.toThrow(
				"manual recovery required",
			);

			expect(host.frozen).toBe(true);
		});

		it("aborts once and stays frozen when a cancelled restart cannot reopen admission", async () => {
			const host = new FakeUpdateHost();
			const drained = Promise.withResolvers<void>();
			const entered = Promise.withResolvers<void>();
			host.drained = async () => {
				entered.resolve();
				await drained.promise;
			};
			host.abort = async (token) => {
				host.calls.push(`abort:${token}`);
				throw new Error("manual recovery required");
			};
			const preparation = new UpdatePreparation(host);

			const restart = preparation.install("2.0.0");
			await entered.promise;
			preparation.cancel();

			await expect(restart).rejects.toThrow("manual recovery required");
			expect(host.calls).toEqual(["prepare:2.0.0", "abort:permit"]);
			expect(host.frozen).toBe(true);
		});

		it("keeps existing recovery snapshots when a blocker stops preparation", async () => {
			const host = new FakeUpdateHost();
			const preparation = new UpdatePreparation(host);
			let discarded = false;
			preparation.register({
				capture: () => ({
					generation: "1",
					blocker: "recover previous draft",
					flush: async () => {},
					discard: async () => {
						discarded = true;
					},
				}),
			});

			await expect(preparation.install("2.0.0")).rejects.toThrow(
				"recover previous draft",
			);

			expect(discarded).toBe(false);
		});
	});

	describe("synchronous flush failures", () => {
		it("settles the remaining participants when one flush throws before returning a promise", async () => {
			const host = new FakeUpdateHost();
			const preparation = new UpdatePreparation(host);
			preparation.register(
				aParticipant(() => {
					throw new Error("save refused");
				}),
			);
			preparation.register(
				aParticipant(async () => {
					host.calls.push("second-saved");
				}),
			);

			await expect(preparation.install("2.0.0")).rejects.toThrow(
				"save refused",
			);

			expect(host.calls).toEqual([
				"prepare:2.0.0",
				"drained:permit",
				"second-saved",
				"abort:permit",
			]);
		});
	});
});
