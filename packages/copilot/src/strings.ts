import { type Strings, createStrings } from '@qordia/i18n';

/** What the copilot's window says, in English. */
const english = {
  newChat: 'New chat',
  chats: 'Chats',
  back: 'Back',
  model: 'The model that answers',
  conversation: 'Conversation',
  question: 'Question',
  placeholder: 'Ask, or say what to do on the desk',
  ask: 'Ask',
  stop: 'Stop',

  startTitle: 'What should I do on your desk?',
  startText: 'Before I open or change something, the desk may ask you.',
  startSees: 'I see what your apps share on this channel.',
  tryOpen: 'Open an app that shows {what}',
  tryWhich: 'Which apps can show {what}?',
  tryWindows: 'What is open on my desk?',
  tryApps: 'What can my apps do?',

  sharedBy: 'shared by {app}',
  nothingShared: 'Nothing is shared on this channel',
  notRead: 'I could not read what is shared on this channel',
  noChannel: 'On no channel, so I see nothing that apps share',
  letItSee: 'Let it see this',

  /** Before, during and after each use of a tool, what it does. */
  waitsTo: 'Waiting to {what}',
  didNot: 'Did not {what}',
  gaveUp: 'Stopped waiting to {what}',
  toFindApps: 'look at the desk’s apps',
  foundApps: 'Looked at the desk’s apps',
  toRead: 'read what is shared',
  readNothing: 'Saw that nothing is shared',
  read: 'Read {what} from {app}',
  readShared: 'Read what is shared',
  toListWindows: 'look at the open windows',
  listedWindows: 'Looked at the open windows',
  toOpen: 'open {app}',
  opened: 'Opened {app}',
  openedWith: 'Opened {app} with {what}',
  toShare: 'share {what}',
  shared: 'Shared {what}',
  toRaise: 'raise {intent}',
  raised: 'Raised {intent}',
  toUse: 'use {tool}',
  used: 'Used {tool}',
  mayAsk: 'If the desk asks you first, it does so in a window of its own.',

  stopped: 'Stopped.',
  limit: 'I stopped after {count} steps, before I was done.',
  goOn: 'Go on',
  tooLong: 'The answer stops here, as it is as long as the model may make it.',
  keptBack: 'The model’s provider kept the rest of this answer back.',
  noAnswer: 'The model did not answer',
  askAgain: 'Ask again',
  noKey: 'The desk has no key for {endpoint}',
  giveKey: 'In the desk’s folder, run this, then ask again:',
  noModel: 'The desk names no model for {title}',
  nameModel: 'In the desk’s qordia.json, give an endpoint that {title} has its model, such as:',
  serverAway: '{server} did not answer, so this chat goes without its tools.',
  toolChanged: '{server} changed its tool {tool}',
  nowSays: 'The model has not read the new description. It says:',
  leaveOut: 'Go on without it',
  allowChange: 'Allow the change',

  noChats: 'The chats that you have are kept here.',
  deleteChat: 'Delete “{title}”',
  deleteAll: 'Delete all chats',
  /** What the same button says once it is pressed. */
  deleteSure: { one: 'Press again to delete it', other: 'Press again to delete all {count}' },
};

export type OwnStrings = Strings<keyof typeof english>;

/** The copilot's strings for a person who reads `languages`, the first of them best. */
export function ownStrings(languages: readonly string[]): OwnStrings {
  return createStrings([...languages, 'en'], {}, { en: english });
}
