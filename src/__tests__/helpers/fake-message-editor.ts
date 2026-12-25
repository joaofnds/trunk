import type {
	MessageToEdit,
	OpenMessageEditor,
} from "../../lib/message-editor.js";

export class FakeMessageEditor {
	readonly opened: MessageToEdit[] = [];

	constructor(private readonly reply: string | null) {}

	readonly open: OpenMessageEditor = async (toEdit) => {
		this.opened.push(toEdit);

		return this.reply;
	};
}
