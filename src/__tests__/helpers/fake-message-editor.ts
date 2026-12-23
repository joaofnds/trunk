/** The editor a merge or a revert asks for its commit message, answered by a user
 *  who writes `reply`, or who cancels it when `reply` is null. */
export class FakeMessageEditor {
	/** Every message it opened with, and the title over it, oldest first. */
	readonly opened: { message: string; title: string }[] = [];

	constructor(private readonly reply: string | null) {}

	readonly open = async (
		message: string,
		title: string,
	): Promise<string | null> => {
		this.opened.push({ message, title });

		return this.reply;
	};
}
