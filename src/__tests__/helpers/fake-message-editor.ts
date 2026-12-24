import type {
	MessageToEdit,
	OpenMessageEditor,
} from "../../lib/message-editor.js";

/** The editor a merge or a revert asks for its commit message, answered by a user
 *  who writes `reply`, or who cancels it when `reply` is null. */
export class FakeMessageEditor {
	/** Every message it opened with, and the title over it, oldest first. */
	readonly opened: MessageToEdit[] = [];

	constructor(private readonly reply: string | null) {}

	readonly open: OpenMessageEditor = async (toEdit) => {
		this.opened.push(toEdit);

		return this.reply;
	};
}
