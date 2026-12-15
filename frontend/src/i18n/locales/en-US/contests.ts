export default {
  title: 'Contests',
  subtitle: 'Supports ACM / ICPC, LeetCode weighted scoring, and OI / IOI real-time scoreboards',
  table: {
    name: 'Contest',
    duration: 'Duration',
    problemCount: 'Problems',
  },
  status: {
    notStarted: 'Upcoming',
    running: 'Running',
    ended: 'Ended',
  },
  virtual: {
    column: 'Virtual',
    open: 'Virtual run',
    title: 'Virtual rounds',
    hint: 'A virtual round reuses the original duration. Others may join within 15 minutes; its scoreboard is isolated from official results.',
    empty: 'No rounds yet. Start the first one below.',
    members: '{count} members',
    joined: 'Joined',
    enter: 'Enter',
    join: 'Join',
    create: 'Start new round',
    createFailed: 'Failed to start virtual round',
    joinFailed: 'Failed to join virtual round',
  },
}
