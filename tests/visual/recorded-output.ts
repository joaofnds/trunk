import type { ErrorOutput } from "./harness.js";

export class RecordedOutput implements ErrorOutput {
	text = "";

	write(text: string): void {
		this.text += text;
	}
}
