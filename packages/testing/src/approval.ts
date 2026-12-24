/** What the desk asks its user to approve, as the approval's window says it. */
export interface Approval {
  /** The window's title, which names the agent. */
  title: string;
  /** What the agent wants to do. */
  wants: string;
  /** What that is about, and what the agent wrote: a label and its value each. */
  details: [label: string, value: string][];
  /** Whether the user may answer `allowUntilSignOut`. */
  lasting: boolean;
}

/** The user's answer: `allowUntilSignOut` also allows the same from then on. */
export type ApprovalAnswer = 'allowOnce' | 'allowUntilSignOut' | 'deny';
