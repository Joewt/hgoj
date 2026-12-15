export default {
  header: {
    contestLink: '← Contest #{id} / {label}',
  },
  emailVerificationRequired:
    'Please verify your email in Profile Settings before submitting public problems or running custom tests (+1 bonus point).',
  tabs: {
    statement: 'Statement',
    solutions: 'Solutions',
    discussion: 'Discussion',
  },
  favorite: {
    add: 'Add to Favorites',
    remove: 'Remove from Favorites',
    loginRequired: 'Please log in to favorite this problem',
    added: 'Added to favorites',
    removed: 'Removed from favorites',
  },
  lists: {
    addTo: 'Add to Problem List',
    loginRequired: 'Please log in to manage your problem lists',
    addFailed: 'Failed to add to the list',
    removeFailed: 'Failed to remove from the list',
  },
  askJury: {
    open: 'Ask the jury',
    title: 'Ask the jury',
    submit: 'Submit question',
    sent: 'Question submitted',
    failed: 'Failed to submit question',
  },
  layout: {
    stack: 'Switch to stacked layout',
    split: 'Switch to side-by-side layout',
    splitDivider: 'Resize statement and editor',
    resultDivider: 'Resize result panel',
  },
  meta: {
    timeLimit: 'Time Limit: {value} ms',
    memoryLimit: 'Memory Limit: {value} MB',
    accepted: 'Accepted: {accepted} / {total}',
    specialJudge: 'Special Judge',
    source: 'Source: {source}',
  },
  statement: {
    description: 'Description',
    inputFormat: 'Input Format',
    outputFormat: 'Output Format',
    samples: 'Examples',
    sampleGroup: 'Example {index}',
    sampleInput: 'Input',
    sampleOutput: 'Output',
    sampleExplanation: 'Explanation',
    fillIntoCustomRun: 'Fill Test',
    filledIntoCustomRun: 'Filled Example {index} into custom test input',
    showAllSamples: 'Show {count} more example(s)',
    hint: 'Hint',
  },
  tags: {
    reveal: 'Show algorithm tags ({count})',
    label: 'Algorithm Tags:',
  },
  toolbar: {
    resetTemplate: 'Reset Template',
    customRun: 'Custom Test',
    submit: 'Submit Code (⌘↵)',
    submitLogin: 'Log in to Submit',
  },
  live: {
    fetchingData: 'Syncing test data...',
    compiling: 'Compiling code...',
    runningCase: 'Running test case ({done} / {total})...',
    casesFinished: 'Finished {done} test cases...',
    judging: 'Judging...',
    waiting: 'Waiting for live judge node updates...',
  },
  copy: {
    failed: 'Copy failed',
  },
  run: {
    noCode: 'Please enter your code before running',
    requestFailed: 'Custom run request failed',
    failed: 'Custom run failed',
  },
  submit: {
    noCode: 'Please enter your code before submitting',
    failed: 'Submission failed',
  },
  customRun: {
    inputLabel: 'Custom Input (stdin)',
    fillSample: 'Fill Sample',
    run: 'Run Test',
    inputPlaceholder: 'Enter test input...',
    outputLabel: 'Program Output (stdout / stderr)',
    emptyHint:
      'Click "Run Test" to compile and run the current code in an isolated sandbox (not counted as a submission).',
    running: 'Running in the sandbox...',
    emptyOutput: '(no stdout)',
  },
  drawer: {
    submitResult: 'Submission Result',
    viewDetail: 'View Full Details →',
    notSubmitted: 'No submission yet. Click "Submit Code" in the top right corner.',
  },
  listDialog: {
    title: 'Add to My Problem List',
    empty:
      'No personal problem lists yet. Star this problem to favorite it, or create one in Problem Lists.',
    problemCount: '{count} problems',
    manageAll: 'Manage All Lists',
    done: 'Done',
  },
}
