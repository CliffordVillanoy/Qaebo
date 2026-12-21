// Canned replies. No model, no network.
import type { Mode } from './copy.js';

export interface Reply {
  text: string;
  structured: boolean;
}

export function mockReply(mode: Mode, prompt: string): Reply {
  const topic =
    prompt
      .replace(/^(draft an email about)\s*/i, '')
      .replace(/^(draft test cases for|generate test data for|plan my testing for|note:|task:)\s*/i, '')
      .trim()
      .slice(0, 60) || 'your request';
  if (mode === 'test') {
    return {
      structured: true,
      text: `Here are 8 test cases for ${topic}:\n\n1. Valid email and password signs in.\n2. Wrong password shows a clear error.\n3. Empty email is rejected before sending.\n4. Locked account shows the lock message.\n5. Session stays active after refresh.\n6. Logout ends the session.\n7. Expired session returns to sign-in.\n8. Remember-me keeps the user signed in.`,
    };
  }
  if (mode === 'plan') {
    return {
      structured: true,
      text: `Here is a short plan for ${topic}:\n\nMust do\n• Check the token field in the login response (about 30 min)\n• Check session refresh (about 25 min)\n\nCan defer\n• Remember-me (about 15 min)\n\nI assumed you have about 3 hours. Not covered: password reset, SSO.`,
    };
  }
  if (/email/i.test(prompt))
    return {
      structured: true,
      text: 'Subject: Urgent change under test\n\nHi team,\n\nWe are testing an urgent change today. The highest risks are covered first. I will send an update when the must-do checks are done.\n\nThanks',
    };
  return { structured: true, text: `Noted: ${topic}.\n\nI saved it as a short note. You can edit it later in Artifacts.` };
}
