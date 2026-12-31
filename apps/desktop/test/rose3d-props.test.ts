import { Box3, Mesh, Raycaster, Vector3 } from 'three'
import { expect, it } from 'vitest'
import { createProp, poseCup, poseLion } from '../src/rose3d/props'

it.each(['book', 'laptop', 'cake', 'cup', 'drum', 'lion'] as const)('%s fits the v19 frame and reaches its anchor', id => {
  const prop = createProp(id)
  if (id === 'lion') prop.position.add(new Vector3(0, 0.71165, -0.0086))
  const bounds = new Box3().setFromObject(prop)
  const frame = new Box3(new Vector3(-0.38, 0, -0.4), new Vector3(0.38, 1.35, 0.4))
  expect(frame.containsBox(bounds)).toBe(true)
  const anchors = {
    book: [0.07, 0.53, 0.16], laptop: [0.07, 0.48, 0.16], cake: [0.06, 0.61, 0.19],
    cup: [0, 0.57, 0.192], drum: [0, 0.506, 0.216], lion: [0, 1.1, 0.2],
  }
  expect(bounds.containsPoint(new Vector3(...anchors[id]))).toBe(true)
  prop.traverse(mesh => {
    if (mesh instanceof Mesh) {
      expect(mesh.geometry.attributes.position!.array.every(Number.isFinite)).toBe(true)
    }
  })
})

it('exposes only the playable drum skin to front-facing hits', () => {
  const drum = createProp('drum')
  drum.updateMatrixWorld()
  const head = drum.getObjectByName('drum-head')!
  const hit = (x: number, y: number) =>
    new Raycaster(new Vector3(x, y, 1), new Vector3(0, 0, -1)).intersectObject(head)
  expect(hit(0, 0.506).length).toBeGreaterThan(0)
  expect(hit(0.08, 0.52)).toHaveLength(1)
  expect(hit(0, 0.42)).toHaveLength(0)
  expect(hit(0.14, 0.506)).toHaveLength(0)
})

it('animates both lids and the jaw independently without accumulating rotations or covering Rose’s eyes', () => {
  const lion = createProp('lion')
  const jaw = lion.getObjectByName('lion-jaw')!
  const lids = lion.getObjectByName('lion-lids')!
  const rest = [jaw.rotation.x, lids.rotation.x]
  const bill = () => jaw.localToWorld(new Vector3(0, 0, 0.14)).y
  const closed = bill()
  poseLion(lion, 1, 0)
  expect(bill()).toBeLessThan(closed - 0.04)
  expect(lids.rotation.x).toBe(rest[1])
  const open = bill()
  poseLion(lion, 1, 1)
  expect(bill()).toBe(open)
  expect(lids.rotation.x).toBeGreaterThan(rest[1] + 2)
  expect(new Box3().setFromObject(jaw, true).min.y).toBeGreaterThan(0.195)
  poseLion(lion, 0, 0)
  expect([jaw.rotation.x, lids.rotation.x]).toEqual(rest)
})

it('turns both pupils and swings the tassels about their knots, resetting on the next neutral pose', () => {
  const lion = createProp('lion')
  for (const side of [-1, 1]) {
    const eye = lion.getObjectByName('lion-eye-' + side)!
    const tassel = lion.getObjectByName('lion-tassel-' + side)!
    const neutral = eye.rotation.y
    const knot = tassel.position.clone()
    poseLion(lion, 0, 0, 1, -1)
    expect(eye.rotation.y).toBeGreaterThan(neutral)
    expect(tassel.rotation.z).toBeLessThan(0)
    expect(tassel.position).toEqual(knot)
    poseLion(lion, 1, 1, -1, 1)
    expect(eye.rotation.y).toBeLessThan(neutral)
    expect(tassel.rotation.z).toBeGreaterThan(0)
    poseLion(lion, 0, 0)
    expect(eye.rotation.y).toBe(neutral)
    expect(tassel.rotation.z).toBe(0)
  }
  expect(lion.children).toHaveLength(7)
})

it('raises one cup mesh to the lips at a five-degree head tilt and lowers it to the same grip', () => {
  const cup = createProp('cup')
  const grip = cup.position.clone()
  expect(cup.children).toHaveLength(1)
  poseCup(cup, 0.5)
  const halfway = cup.position.y
  poseCup(cup, 1)
  expect(halfway).toBeGreaterThan(grip.y)
  expect(halfway).toBeLessThan(cup.position.y)
  cup.updateMatrixWorld()
  const lips = new Vector3(0, 0.743, 0.197)
  const rim = new Raycaster(lips.clone().setZ(0.17), new Vector3(0, 0, 1)).intersectObject(cup)[0]
  expect(rim.point.distanceTo(lips)).toBeLessThan(0.004)
  poseCup(cup, 0)
  expect(cup.position).toEqual(grip)
  expect(cup.rotation.x).toBeCloseTo(0)
})
