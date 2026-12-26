import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
import { isEnabled } from "../../../src/drive-gestures.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import { enabledControl } from "./dom.js";

const PUSH = '[aria-label="Push"]';
const PULL_OPTIONS = '[aria-label="Pull options"]';
const PULL_REBASE = "Pull (rebase)";
const RECOVERY = '[data-testid="push-recovery"]';
const RECOVERY_TEXT = '[data-testid="push-recovery-text"]';
const FORCE_PUSH = "Force Push";

export interface Recovery {
	readonly text: string;
	readonly actions: readonly string[];
}

/**
 * The remote operations the toolbar offers, and the prompt a refused push
 * raises. Every gesture waits for its control to be enabled before clicking:
 * the toolbar disables both while an operation is in flight and jsdom drops a
 * click on a disabled button silently, so the wait is also how a gesture waits
 * out the one before it.
 */
export class RemoteDriver {
	constructor(private readonly menu: FakeMenu) {}

	async push(): Promise<void> {
		const button = await waitFor("an enabled push button", () =>
			enabledControl(PUSH),
		);

		button.click();
	}

	async pullRebase(): Promise<void> {
		const chevron = await waitFor("an enabled pull-options button", () =>
			enabledControl(PULL_OPTIONS),
		);

		chevron.click();

		await waitFor(`the ${PULL_REBASE} option`, () =>
			this.menu.offers(PULL_REBASE) ? true : null,
		);

		this.menu.choose(PULL_REBASE);
	}

	async pullFromRecovery(): Promise<void> {
		const button = await waitFor(
			"the prompt's enabled Pull",
			() =>
				Array.from(
					document.querySelectorAll<HTMLButtonElement>(`${RECOVERY} button`),
				).find((action) => textOf(action) === "Pull" && isEnabled(action)) ??
				null,
		);

		button.click();
	}

	/**
	 * The prompt once it is offering the action that resolves the failure, and
	 * null until then. The same surface carries a plain message and a lone
	 * Dismiss button while the target and operation probes are in flight, so a
	 * reader keyed on the surface itself would settle on that instead.
	 */
	recovery(): Recovery | null {
		const surface = document.querySelector(RECOVERY);
		if (!surface) return null;

		const actions = Array.from(surface.querySelectorAll("button")).map(
			(action) => textOf(action),
		);
		if (!actions.includes(FORCE_PUSH)) return null;

		return { text: textOf(surface.querySelector(RECOVERY_TEXT)), actions };
	}

	message(): string | null {
		const surface = document.querySelector(RECOVERY);
		if (!surface) return null;

		return textOf(surface.querySelector(RECOVERY_TEXT));
	}
}
