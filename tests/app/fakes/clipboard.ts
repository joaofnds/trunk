import { type TauriFake, UnknownFakeCommand } from "./index.js";

export class FakeClipboard implements TauriFake {
	readonly plugin = "clipboard-manager";
	private copied: string | null = null;
	private refusal: string | null = null;

	get text(): string | null {
		return this.copied;
	}

	refuseWrites(reason: string): void {
		this.refusal = reason;
	}

	reset(): void {
		this.copied = null;
		this.refusal = null;
	}

	answer(command: string, args: Record<string, unknown>): unknown {
		if (command !== "write_text") {
			throw new UnknownFakeCommand(this.plugin, command);
		}

		if (this.refusal !== null) throw this.refusal;

		this.copied = String(args.text);

		return null;
	}
}
