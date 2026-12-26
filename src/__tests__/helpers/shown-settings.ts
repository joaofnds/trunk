import { render, screen } from "@testing-library/svelte";
import SettingsDialog from "../../components/settings/SettingsDialog.svelte";
import type {
	CommandError,
	SharingKind,
	SharingState,
} from "../../lib/command-replies.js";
import { ViewSettings } from "../../lib/view-settings.svelte.js";
import { repliesShown } from "./replies-shown.js";
import { aSharingState, SHARING_KINDS } from "./sharing-fixture.js";

export function sharingAs(kind: SharingKind["kind"]): SharingState {
	return aSharingState(SHARING_KINDS[kind], {
		canTurnOn: kind === "off",
		canTurnOff: kind !== "off",
	});
}

export function failing(message: string): () => never {
	return () => {
		throw { code: "io_error", message } satisfies CommandError;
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
