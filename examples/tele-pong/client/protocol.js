const FIELD = {
  width: 960,
  height: 540,
  inset: 46,
  paddleWidth: 14,
  paddleHeight: 100,
  radius: 9,
  paddleSpeed: 1050,
};
function clampPaddle(y) {
  return Math.max(
    FIELD.paddleHeight / 2,
    Math.min(FIELD.height - FIELD.paddleHeight / 2, y),
  );
}
export { FIELD, clampPaddle };
