param([string]$Names,[string]$Out='sheet')
Add-Type -AssemblyName System.Drawing; $n=$Names -split ','; $d=Join-Path $PSScriptRoot 'shots'
$im=@($n|%{[Drawing.Image]::FromFile("$d\$_.png")})
$b=[Drawing.Bitmap]::new(620,[int](($im|measure Height -Sum).Sum+$n.Count*28)); $g=[Drawing.Graphics]::FromImage($b); $g.Clear('White'); $f=[Drawing.Font]::new('Segoe UI',12); $y=0
for($i=0;$i -lt $n.Count;$i++){ $g.DrawString($n[$i],$f,[Drawing.Brushes]::Black,4,$y); $y+=24; $g.DrawImage($im[$i],0,$y,$im[$i].Width,$im[$i].Height); $y+=$im[$i].Height+4 }
$b.Save("$d\$Out.png")
