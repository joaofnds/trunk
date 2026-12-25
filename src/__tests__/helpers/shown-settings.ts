import { render, screen } from "@testing-library/svelte";
import SettingsDialog from "../../components/settings/SettingsDialog.svelte";
import type { SharingState } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import { ViewSettings } from "../../lib/view-settings.svelte.js";
import { repliesShown } from "./replies-shown.js";
import { aSharingState } from "./sharing-fixture.js";

export function sharingAs(kind: SharingState["kind"]): SharingState {
	return aSharingState({
		kind,
		canTurnOn: kind === "off",
		canTurnOff: kind !== "off",
	});
}

export function failing(message: string): () => never {
	return () => {
		throw { code: "io_error", message } satisfies TrunkError;
	};
}

export class ShownSettings {
	closes = 0;
	readonly #view = render(SettingsDialog, {
		props: {
			focused: true,
			diffPreferences: null,
			machineGrouping: new ViewSettings().machineGrouping,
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

	async leaveAndReturn(): Promise<void> {
		await this.#view.rerender({ focused: false });
		await this.#view.rerender({ focused: true });
		await repliesShown();
	}

	async turnSwitch(): Promise<void> {
		screen
			.getByRole("switch", { name: "Share this Mac's repositories" })
			.click();
		await repliesShown();
	}
}
