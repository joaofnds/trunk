import { type TauriFake, UnknownFakeCommand } from "./index.js";

const DEFAULT_OK = "Yes";
const DISMISSED = "";

interface HeldChoice {
	readonly entered: Promise<void>;
	choose(path: string): void;
}

/** A dismissed question is the default, so a test that never says otherwise
 *  cannot silently confirm a branch deletion or a rebase abort. */
export class FakeDialog implements TauriFake {
	readonly plugin = "dialog";
	private readonly messages: string[] = [];
	private readonly asked: string[] = [];
	private readonly confirmLabels: string[] = [];
	private confirming = false;
	private chosen: string | null = null;
	private heldChoice: (() => Promise<string>) | null = null;
	private refusal: string | null = null;
	private whileOpen: ((question: string) => void) | null = null;

	get shown(): readonly string[] {
		return this.messages;
	}

	get questions(): readonly string[] {
		return this.asked;
	}

	get confirmButtons(): readonly string[] {
		return this.confirmLabels;
	}

	refuses(reason: string): void {
		this.refusal = reason;
	}

	confirms(): void {
		this.confirming = true;
	}

	dismisses(): void {
		this.confirming = false;
	}

	whileAsking(effect: (question: string) => void): void {
		this.whileOpen = effect;
	}

	chooses(path: string): void {
		this.chosen = path;
	}

	holdNextChoice(): HeldChoice {
		const entered = Promise.withResolvers<void>();
		const choice = Promise.withResolvers<string>();
		this.heldChoice = () => {
			this.heldChoice = null;
			entered.resolve();

			return choice.promise;
		};

		return { entered: entered.promise, choose: choice.resolve };
	}

	reset(): void {
		this.messages.length = 0;
		this.asked.length = 0;
		this.confirmLabels.length = 0;
		this.refusal = null;
		this.confirming = false;
		this.chosen = null;
		this.heldChoice = null;
		this.whileOpen = null;
	}

	answer(command: string, args: Record<string, unknown>): unknown {
		if (this.refusal !== null) throw this.refusal;

		switch (command) {
			case "message": {
				const text = String(args.message);
				this.messages.push(text);
				if (offersAChoice(args.buttons)) {
					this.asked.push(text);
					this.confirmLabels.push(okLabelOf(args.buttons));
					const effect = this.whileOpen;
					this.whileOpen = null;
					effect?.(text);
				}

				return this.confirming ? okLabelOf(args.buttons) : DISMISSED;
			}
			case "open":
				return this.heldChoice === null ? this.chosen : this.heldChoice();
			default:
				throw new UnknownFakeCommand(this.plugin, command);
		}
	}
}

/**
 * `ask()` reports the button the user pressed by comparing the plugin's answer
 * against the label it asked for, so confirming means returning that exact
 * label rather than a boolean. Custom labels reach the plugin as
 * `{ OkCancelCustom: [ok, cancel] }` or `{ OkCustom: ok }`.
 */
function okLabelOf(buttons: unknown): string {
	if (typeof buttons !== "object" || buttons === null) return DEFAULT_OK;

	if ("OkCancelCustom" in buttons && Array.isArray(buttons.OkCancelCustom)) {
		return String(buttons.OkCancelCustom[0]);
	}

	if ("OkCustom" in buttons) return String(buttons.OkCustom);

	return DEFAULT_OK;
}

/** `message()` sends no buttons, or one OK button, and `ask()` and `confirm()` send
 *  a pair. */
function offersAChoice(buttons: unknown): boolean {
	if (typeof buttons === "string") return buttons !== "Ok";

	if (typeof buttons !== "object" || buttons === null) return false;

	return "OkCancelCustom" in buttons || "YesNoCancelCustom" in buttons;
}
