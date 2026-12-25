import { SvelteMap } from "svelte/reactivity";
import type { FolderThere, Mac, Macs, Recent } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";
import type { MinuteClock } from "../minute-clock.svelte.js";
import { failedWith, type MacStanding, standingOf } from "./mac-standing.js";

export class MachineAnswers {
	#macs = $state.raw<Macs | null>(null);
	readonly #recents = new SvelteMap<string, Recent>();
	readonly #homes = new SvelteMap<string, string>();

	constructor(private readonly clock: MinuteClock) {}

	/** The Macs, `null` until they are listed or where they could not be. */
	get macs(): Macs | null {
		return this.#macs;
	}

	recentOf(machine: string): Recent | undefined {
		return this.#recents.get(machine);
	}

	homeOf(machine: string): string | undefined {
		return this.#homes.get(machine);
	}

	standingOf(mac: Mac): MacStanding {
		return standingOf(mac, this.recentOf(mac.name), this.clock.minute);
	}

	async askAll(): Promise<void> {
		this.#macs = await safeInvoke("list_macs").catch(() => null);
		if (this.#macs?.kind !== "listed") return;

		for (const { name, online } of this.#macs.macs) {
			if (online) void this.#ask(name);
		}
	}

	async reconnect(machine: string): Promise<void> {
		this.#recents.delete(machine);

		await Promise.allSettled([safeInvoke("reconnect_machine", { machine })]);
		await this.#ask(machine);
	}

	lost(machine: string): void {
		this.#recents.set(machine, { kind: "not_connected" });
	}

	async listFolder(
		machine: string,
		{ named }: { readonly named: string },
	): Promise<FolderThere> {
		const folder = await safeInvoke("machine_folder", {
			machine,
			folder: named,
		}).catch(failedWith);

		if (named === "~" && folder.kind === "listed") {
			this.#homes.set(machine, folder.path);
		}

		return folder;
	}

	async #ask(machine: string): Promise<void> {
		const recent = await safeInvoke("machine_recent_repositories", {
			machine,
		}).catch(failedWith);
		this.#recents.set(machine, recent);
	}
}
