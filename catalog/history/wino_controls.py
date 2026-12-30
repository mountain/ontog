"""Original Wino-Case checks. Only the executable path is supplied by the caller."""
import itertools
import json
import subprocess


def evaluate(exe, home):

    def invoke(*args, reject=False):
        p = subprocess.run([exe, *args], cwd=home, capture_output=True,
                           encoding='utf-8', timeout=30)
        if reject:
            if p.returncode != 1 or p.stdout or 'no exact question' not in p.stderr:
                raise ValueError((args, p))
            return
        if p.returncode:
            raise ValueError((args, p.stderr))
        header, *items = p.stdout.rstrip().split('\n\n')
        keys = [s.rstrip('}').split(':')[1] for s in header.split('｜')]
        rows = [dict(zip(keys, item.splitlines(), strict=True)) for item in items]
        stats = json.loads(p.stderr)
        if len(rows) != stats['rows']:
            raise ValueError('wrong row count')
        return rows

    def names(rows):
        # The role is a query result. Project that column without any scoring.
        return [r[r['referent']] for r in rows]

    win = 'Sarah was a much better surgeon than Maria so _ always got the easier cases.'
    result = invoke('ask', 'en', win)
    if names(result) != ['Maria']:
        raise ValueError(result)
    for options in [('Sarah','Maria'), ('Maria','Sarah')]:
        if options.index(names(result)[0]) != options.index('Maria'):
            raise ValueError('incorrect option rendering')
    rows = []
    people = [('小张','Xiao Zhang'),('小李','Xiao Li'),('小陈','Xiao Chen')]
    words = [('更好','better'),('更差','worse')]
    cases = [('更容易','easier'),('更困难','harder')]
    schemes = [('', ''),('分配方式为轮班。','Assignment scheme: rotation. '),
               ('分配方式为带教。','Assignment scheme: teaching. ')]
    for ((az,a),(bz,b)), (zq,q), (zd,d), (zs,s) in itertools.product(
            itertools.permutations(people,2), words, cases, schemes):
        zh = f'{zs}{az}是比{bz}{zq}的外科医生，所以 _ 总是得到{zd}处理的医疗案例。'
        en = f'{s}{a} is a much {q} surgeon than {b}, so _ always gets the {d} cases.'
        zr, er = invoke('ask','zh',zh), invoke('ask','en',en)
        if zr != er:
            raise ValueError(('language mismatch',zh,en,zr,er))
        # Test oracle alone. No reference labels are passed to OntoG.
        high, low = (a,b) if q == 'better' else (b,a)
        standard, other = (low,high) if d == 'easier' else (high,low)
        expected = {a,b} if 'rotation' in s else {other if 'teaching' in s else standard}
        if set(names(zr)) != expected or len(zr) != len(expected):
            raise ValueError((zh,expected,zr))
        rows.append(dict(zh=zh,en=en,referents=names(zr),proofs=zr))

    controls = {}
    for frame, word, expected in [('ordinary','better','unique'),
                                  ('rotation','better','ambiguous'),
                                  ('teaching','better','unique'),
                                  ('contrast','better','unique'),
                                  ('neither','better','infeasible'),
                                  ('ordinary','more famous','no-model')]:
        args = ['a=Xiao Zhang','b=Xiao Li','profession=surgeon','clue=easier',
                'frame='+frame, 'comparison='+word]
        record = {g:invoke('run',g,*args) for g in
                  ['applicable','alone','feasible','arrangements','resolve','diagnose']}
        if record['diagnose'][0]['reading'] != expected:
            raise ValueError((frame,record))
        if frame=='contrast' and (len(record['alone'])!=2 or names(record['feasible'])!=['Xiao Li']):
            raise ValueError('peer requirement was not active')
        if frame=='ordinary' and word=='better':
            if len(record['feasible'])!=2 or [r['score'] for r in record['arrangements']]!=['5','7']:
                raise ValueError(record)
        controls[frame+' / '+word]=record
    invoke('ask','en',win.replace('_','she'),reject=True)
    return dict(original=dict(text=win,proof=result),paired=len(rows),
                controls=controls,examples=rows,unseen_pronoun='no exact match')
