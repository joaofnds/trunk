import type { UpdatePermit } from "../command-replies.js";

export interface UpdateCapture {
	readonly generation: string;
	readonly blocker: string | null;
	flush(permit: UpdatePermit): Promise<void>;
	discard?(): Promise<void>;
}

export interface UpdateParticipant {
	capture(): UpdateCapture;
}

export interface PreparationHost {
	prepare(version: string): Promise<UpdatePermit>;
	drained(permit: UpdatePermit): Promise<void>;
	install(version: string, permit: UpdatePermit): Promise<void>;
	abort(permit: UpdatePermit): Promise<unknown>;
	setFrozen(frozen: boolean): void;
	settle(): Promise<void>;
	setWaiting(waiting: boolean): void;
}

interface Capture {
	readonly participant: UpdateParticipant;
	readonly capture: UpdateCapture;
}

export class UpdatePreparation {
	private readonly participants = new Set<UpdateParticipant>();
	private running = false;
	private stopWaiting: (() => void) | null = null;

	constructor(private readonly host: PreparationHost) {}

	register(participant: UpdateParticipant): () => void {
		this.participants.add(participant);
		return () => this.participants.delete(participant);
	}

	async install(version: string): Promise<void> {
		if (this.running) throw new Error("An update is already being prepared.");

		this.running = true;
		try {
			this.refuseBlocked();
			if (await this.unlessCancelled(this.host.settle())) {
				await this.prepareAndInstall(version);
			}
		} finally {
			this.running = false;
		}
	}

	cancel(): void {
		this.stopWaiting?.();
	}

	private refuseBlocked(): void {
		for (const participant of this.participants) {
			const blocker = participant.capture().blocker;
			if (blocker) throw new Error(blocker);
		}
	}

	private async unlessCancelled(work: Promise<void>): Promise<boolean> {
		const cancelled = new Promise<false>((resolve) => {
			this.stopWaiting = () => resolve(false);
		});
		this.host.setWaiting(true);
		try {
			return await Promise.race([work.then(() => true), cancelled]);
		} finally {
			this.stopWaiting = null;
			this.host.setWaiting(false);
		}
	}

	private async prepareAndInstall(version: string): Promise<void> {
		this.host.setFrozen(true);
		let captures: Capture[];
		let permit: UpdatePermit;
		try {
			captures = this.capture();
			permit = await this.host.prepare(version);
		} catch (error) {
			this.host.setFrozen(false);
			throw error;
		}

		try {
			if (await this.unlessCancelled(this.host.drained(permit))) {
				await this.flushAndInstall(version, permit, captures);
				return;
			}
		} catch (error) {
			await this.stop(permit, captures, error);
			throw error;
		}

		await this.stop(permit, captures, null);
	}

	private capture(): Capture[] {
		const captures = Array.from(this.participants).map((participant) => ({
			participant,
			capture: participant.capture(),
		}));

		for (const { capture } of captures) {
			if (capture.blocker) throw new Error(capture.blocker);
		}

		return captures;
	}

	private async flushAndInstall(
		version: string,
		permit: UpdatePermit,
		captures: readonly Capture[],
	): Promise<void> {
		const results = await Promise.allSettled(
			captures.map(({ capture }) =>
				Promise.resolve().then(() => capture.flush(permit)),
			),
		);
		for (const result of results) {
			if (result.status === "rejected") throw result.reason;
		}
		if (captures.length !== this.participants.size) {
			throw new Error(
				"Open editors changed while preparing the update. Try again.",
			);
		}

		for (const { participant, capture } of captures) {
			const current = participant.capture();
			if (
				!this.participants.has(participant) ||
				current.blocker ||
				current.generation !== capture.generation
			) {
				throw new Error(
					"A draft changed while preparing the update. Try again.",
				);
			}
		}

		await this.host.install(version, permit);
	}

	private async stop(
		permit: UpdatePermit,
		captures: readonly Capture[],
		cause: unknown,
	): Promise<void> {
		await this.host.abort(permit);
		this.host.setFrozen(false);

		const cleanup = await Promise.allSettled(
			captures.map(({ capture }) =>
				Promise.resolve().then(() => capture.discard?.()),
			),
		);
		const failures = cleanup.flatMap((result) =>
			result.status === "rejected" ? [result.reason] : [],
		);

		if (failures.length > 0) {
			throw new AggregateError(
				cause === null ? failures : [cause, ...failures],
				"The update was stopped, but some recovery snapshots could not be cleared. You can keep working; draft recovery may need attention on the next launch.",
			);
		}
	}
}
