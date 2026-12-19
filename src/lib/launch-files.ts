/**
 * The files the app was launched with (a double-clicked .hl7), and the
 * files later launches hand to this window (single instance): each opens
 * as a tab.
 *
 * Startup does not wait for them. An open can take as long as the user
 * likes (the question before a large file) or never end (a file on a
 * network share that stopped answering), and the steps after it in
 * startup (the close request that asks about unsaved tabs, the licence
 * and the trial banner, the custom shortcuts) were left undone meanwhile:
 * the window then closed without asking.
 */

export interface LaunchFileSource {
	/** Hands every list of files a later launch forwards to `handler`. */
	listen(handler: (paths: string[]) => void): Promise<unknown>;
	/** The files this launch was given. The backend keeps forwarded files
	 *  until this is called and sends them afterwards, so listening first
	 *  loses none. */
	drain(): Promise<string[]>;
}

/**
 * Listen for forwarded files, then open the launch files: returns once
 * both are set going, without waiting for any file to open. The files of
 * one list open one after another, in order.
 */
export async function receiveLaunchFiles(
	source: LaunchFileSource,
	open: (path: string) => Promise<void>,
): Promise<void> {
	await source.listen((paths) => void openInTurn(paths, open));
	void openInTurn(await source.drain(), open);
}

/** Open `paths` one after another; one that fails does not keep the
 *  others shut (the open reports its own failures). */
async function openInTurn(paths: string[], open: (path: string) => Promise<void>): Promise<void> {
	for (const path of paths) {
		try {
			await open(path);
		} catch {
			/* reported by the open */
		}
	}
}
