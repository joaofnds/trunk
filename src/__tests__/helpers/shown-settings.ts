import { render, screen } from "@testing-library/svelte";
import SettingsDialog from "../../components/settings/SettingsDialog.svelte";
import type { SharingState } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import { repliesShown } from "./replies-shown.js";
import { aSharingState } from "./sharing-fixture.js";

/** How sharing stands in `kind`, with Turn On offered only while it is off. */
export function sharingAs(kind: SharingState["kind"]): SharingState {
	return aSharingState({
		kind,
		canTurnOn: kind === "off",
		canTurnOff: kind !== "off",
	});
}

/** An answer that fails, saying `message`. */
export function failing(message: string): () => never {
	return () => {
		throw { code: "io_error", message } satisfies TrunkError;
	};
}

/** The settings of a window that has the focus. */
export class ShownSettings {
	closes = 0;
	readonly #view = render(SettingsDialog, {
		props: {
			focused: true,
			diffPreferences: null,
			onclose: () => {
				this.closes += 1;
			},
		},
	});

	private constructor() {}

	static async show(): Promise<ShownSettings> {
		const settings = new ShownSettings();
		await repliesShown();

		return settings;
	}

	/** Leaves the window for another and comes back to it. */
	async leaveAndReturn(): Promise<void> {
		await this.#view.rerender({ focused: false });
		await this.#view.rerender({ focused: true });
		await repliesShown();
	}

	/** Turns the switch that shares this Mac's repositories. */
	async turnSwitch(): Promise<void> {
		screen
			.getByRole("switch", { name: "Share this Mac's repositories" })
			.click();
		await repliesShown();
	}
}
