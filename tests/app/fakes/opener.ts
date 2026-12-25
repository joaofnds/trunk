import { type TauriFake, UnknownFakeCommand } from "./index.js";

export class FakeOpener implements TauriFake {
	readonly plugin = "opener";
	private readonly urls: string[] = [];

	get opened(): readonly string[] {
		return this.urls;
	}

	reset(): void {
		this.urls.length = 0;
	}

	answer(command: string, args: Record<string, unknown>): unknown {
		if (command !== "open_url") {
			throw new UnknownFakeCommand(this.plugin, command);
		}

		this.urls.push(String(args.url));

		return null;
	}
}
